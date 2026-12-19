//! Slash commands. Each struct describes one command: `CreateCommand`
//! generates the definition sent to Discord, and `CommandModel` parses an
//! incoming interaction back into the struct. Discord enforces the
//! min/max limits before the bot ever sees the command.

use std::fmt::Write as _;

use anyhow::{Context as _, Result};
use twilight_interactions::command::{CommandModel, CreateCommand};
use twilight_model::application::command::Command;
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::application::interaction::{Interaction, InteractionData};
use twilight_model::channel::message::MessageFlags;
use twilight_model::http::interaction::InteractionResponse;
use twilight_util::builder::interaction_response::ChannelMessageBuilder;

use crate::{Context, NO_PINGS, db, fun};

#[derive(CommandModel, CreateCommand)]
#[command(name = "roll", desc = "Roll some dice")]
pub struct RollCommand {
    /// Sides per die
    #[command(min_value = 2, max_value = 1000)]
    sides: i64,
    /// Number of dice (default 1)
    #[command(min_value = 1, max_value = 100)]
    count: Option<i64>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "say", desc = "Make Kaichi say something")]
pub struct SayCommand {
    /// What to say
    #[command(max_length = 2000)]
    message: String,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "score", desc = "Show the Wordle leaderboard")]
pub struct ScoreCommand;

#[derive(CommandModel, CreateCommand)]
#[command(
    name = "clearscore",
    desc = "Reset the Wordle leaderboard (owner only)"
)]
pub struct ClearScoreCommand;

#[derive(CommandModel, CreateCommand)]
#[command(name = "ping", desc = "Check Kaichi's latency")]
pub struct PingCommand;

/// Every command, for registering with Discord at startup.
pub fn all() -> Vec<Command> {
    vec![
        RollCommand::create_command().into(),
        SayCommand::create_command().into(),
        ScoreCommand::create_command().into(),
        ClearScoreCommand::create_command().into(),
        PingCommand::create_command().into(),
    ]
}

/// Routes a slash command to its handler.
pub async fn handle(ctx: &Context, interaction: &Interaction) -> Result<()> {
    let Some(InteractionData::ApplicationCommand(data)) = &interaction.data else {
        return Ok(()); // buttons, autocomplete, ...: not used yet
    };
    let data: &CommandData = data;
    let input = || data.clone().into();

    let reply = match data.name.as_str() {
        "roll" => roll(&RollCommand::from_interaction(input())?)?,
        "say" => say(ctx, interaction, SayCommand::from_interaction(input())?).await?,
        "score" => score(ctx).await?,
        "clearscore" => clear_score(ctx, interaction).await?,
        "ping" => ping(ctx),
        other => {
            tracing::warn!(command = other, "unknown command");
            return Ok(());
        }
    };

    ctx.http
        .interaction(ctx.app_id)
        .create_response(interaction.id, &interaction.token, &reply)
        .await?;
    Ok(())
}

/// A reply everyone can see. User text can't ping @everyone, roles or users.
fn public(text: impl Into<String>) -> InteractionResponse {
    ChannelMessageBuilder::new()
        .content(text)
        .allowed_mentions(NO_PINGS.clone())
        .build()
}

/// A reply only the person who ran the command can see.
fn private(text: impl Into<String>) -> InteractionResponse {
    ChannelMessageBuilder::new()
        .content(text)
        .flags(MessageFlags::EPHEMERAL)
        .build()
}

fn roll(cmd: &RollCommand) -> Result<InteractionResponse> {
    // Discord already enforced the ranges above, so these can't fail; a
    // checked conversion just makes that explicit instead of a silent `as`.
    let count = u32::try_from(cmd.count.unwrap_or(1))?;
    let sides = u32::try_from(cmd.sides)?;
    Ok(public(fun::roll(count, sides).to_string()))
}

async fn say(
    ctx: &Context,
    interaction: &Interaction,
    cmd: SayCommand,
) -> Result<InteractionResponse> {
    let channel = interaction.channel.as_ref().context("no channel")?;
    // Post as a normal message so it doesn't show "X used /say".
    ctx.http
        .create_message(channel.id)
        .content(&cmd.message)
        .allowed_mentions(Some(&NO_PINGS))
        .await?;
    Ok(private("Said it 🤫"))
}

async fn score(ctx: &Context) -> Result<InteractionResponse> {
    let board = db::leaderboard(&ctx.db).await?;
    if board.is_empty() {
        return Ok(public("No scores yet! Paste your Wordle results in chat."));
    }
    let mut text = String::from("**Wordle leaderboard**\n");
    for (rank, s) in board.iter().enumerate() {
        let games = if s.played == 1 { "game" } else { "games" };
        writeln!(
            text,
            "{}. {}: {} ({} {games})",
            rank + 1,
            s.username,
            s.points,
            s.played
        )?;
    }
    Ok(public(text))
}

async fn clear_score(ctx: &Context, interaction: &Interaction) -> Result<InteractionResponse> {
    let caller = interaction.author_id();
    if caller != Some(ctx.owner_id) {
        return Ok(private("Only the bot owner can do that."));
    }
    let removed = db::clear(&ctx.db).await?;
    Ok(private(format!(
        "Scoreboard cleared ({removed} results removed)."
    )))
}

fn ping(ctx: &Context) -> InteractionResponse {
    match ctx.latency {
        Some(latency) => public(format!(
            "Pong! Gateway latency is {}ms",
            latency.as_millis()
        )),
        None => public("Pong! (still measuring latency)"),
    }
}

#[cfg(test)]
mod tests {
    /// Runs the same checks Discord applies (name format, description
    /// length, option limits) so a bad definition fails here, not at startup.
    #[test]
    fn commands_are_valid() {
        let commands = super::all();
        assert_eq!(commands.len(), 5);
        for command in &commands {
            twilight_validate::command::command(command)
                .unwrap_or_else(|e| panic!("/{}: {e}", command.name));
        }
    }
}
