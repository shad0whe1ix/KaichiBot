//! Kaichi: a small Discord bot, built on Twilight.
//!
//! Startup: read config, open the database, register slash commands, then
//! loop over gateway events. Each event is handled in its own task so a slow
//! reply never blocks the next event.

mod commands;
mod db;
mod fun;

use std::env;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use anyhow::{Context as _, Result};
use sqlx::SqlitePool;
use twilight_gateway::{
    CloseFrame, Event, EventTypeFlags, Intents, Shard, ShardId, StreamExt as _,
};
use twilight_http::Client;
use twilight_http::request::channel::reaction::RequestReactionType;
use twilight_model::channel::Message;
use twilight_model::channel::message::AllowedMentions;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, GuildMarker, UserMarker};

/// Allowed mentions that ping nobody: used whenever the bot echoes user text.
pub static NO_PINGS: LazyLock<AllowedMentions> = LazyLock::new(AllowedMentions::default);

/// Shared state, cloned cheaply (it's mostly `Arc`s) into each event's task.
#[derive(Clone)]
pub struct Context {
    pub http: Arc<Client>,
    pub db: SqlitePool,
    pub app_id: Id<ApplicationMarker>,
    pub owner_id: Id<UserMarker>,
    pub bot_id: Id<UserMarker>,
    /// Grows with each mention: ":3?", ":3??", ...
    pub owo_count: Arc<AtomicU32>,
    /// Gateway heartbeat latency when the event arrived.
    pub latency: Option<Duration>,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok(); // load .env if present
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("TLS provider already installed");

    let token = env::var("DISCORD_TOKEN").context("set DISCORD_TOKEN (see .env.example)")?;
    let db_url = env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://kaichi.db?mode=rwc".into());

    let db = db::connect(&db_url).await?;
    let http = Arc::new(Client::new(token.clone()));

    let app = http.current_user_application().await?.model().await?;
    let owner_id = match env::var("OWNER_ID") {
        Ok(id) => id.parse().context("OWNER_ID must be a user ID")?,
        Err(_) => app.owner.as_ref().context("set OWNER_ID")?.id,
    };
    let bot_id = http.current_user().await?.model().await?.id;

    register_commands(&http, app.id).await?;

    let mut ctx = Context {
        http,
        db,
        app_id: app.id,
        owner_id,
        bot_id,
        owo_count: Arc::new(AtomicU32::new(0)),
        latency: None,
    };

    let intents = Intents::GUILDS
        | Intents::GUILD_MESSAGES
        | Intents::DIRECT_MESSAGES
        // Privileged: enable "Message Content Intent" in the Developer Portal.
        | Intents::MESSAGE_CONTENT;
    let mut shard = Shard::new(ShardId::ONE, token, intents);
    let wanted =
        EventTypeFlags::READY | EventTypeFlags::MESSAGE_CREATE | EventTypeFlags::INTERACTION_CREATE;

    loop {
        let item = tokio::select! {
            item = shard.next_event(wanted) => item,
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("shutting down");
                shard.close(CloseFrame::NORMAL);
                break;
            }
        };
        let event = match item {
            Some(Ok(event)) => event,
            // Twilight reconnects by itself; these are just worth logging.
            Some(Err(error)) => {
                tracing::warn!(?error, "error receiving event");
                continue;
            }
            None => break,
        };

        ctx.latency = shard.latency().average();
        let ctx = ctx.clone();
        tokio::spawn(async move {
            if let Err(error) = handle_event(ctx, event).await {
                tracing::error!(?error, "error handling event");
            }
        });
    }
    Ok(())
}

/// Registers slash commands in `DEV_GUILD_ID` if set (instant), else globally.
async fn register_commands(http: &Client, app_id: Id<ApplicationMarker>) -> Result<()> {
    let commands = commands::all();
    let interaction = http.interaction(app_id);
    match env::var("DEV_GUILD_ID") {
        Ok(guild) => {
            let guild: Id<GuildMarker> =
                guild.parse().context("DEV_GUILD_ID must be a server ID")?;
            interaction.set_guild_commands(guild, &commands).await?;
            tracing::info!(%guild, "registered commands in dev server");
        }
        Err(_) => {
            interaction.set_global_commands(&commands).await?;
            tracing::info!("registered global commands");
        }
    }
    Ok(())
}

async fn handle_event(ctx: Context, event: Event) -> Result<()> {
    match event {
        Event::Ready(ready) => {
            tracing::info!(
                user = %ready.user.name,
                guilds = ready.guilds.len(),
                "logged in"
            );
        }
        Event::InteractionCreate(interaction) => commands::handle(&ctx, &interaction).await?,
        Event::MessageCreate(message) => handle_message(&ctx, &message).await?,
        _ => {}
    }
    Ok(())
}

/// Reactions to ordinary chat messages (no command needed).
async fn handle_message(ctx: &Context, message: &Message) -> Result<()> {
    if message.author.bot {
        return Ok(());
    }
    let channel = message.channel_id;
    let send = |text: String| async move {
        ctx.http
            .create_message(channel)
            .content(&text)
            .allowed_mentions(Some(&NO_PINGS))
            .await
    };

    if let Some(result) = fun::parse_wordle(&message.content) {
        let name = message
            .author
            .global_name
            .as_ref()
            .unwrap_or(&message.author.name);
        let new = db::record_wordle(&ctx.db, message.author.id.get(), name, &result).await?;
        // ✅ = scored, 🔁 = this puzzle was already posted
        let emoji = RequestReactionType::Unicode {
            name: if new { "✅" } else { "🔁" },
        };
        ctx.http
            .create_reaction(channel, message.id, &emoji)
            .await?;
    }

    if message.mentions.iter().any(|m| m.id == ctx.bot_id) {
        let reply = if message.content.split_whitespace().count() == 1 {
            "(ㅇㅅㅇ )?! he-hewwo?".to_owned()
        } else {
            let n = ctx.owo_count.fetch_add(1, Ordering::Relaxed) + 1;
            format!(":3{}", "?".repeat(n.min(50) as usize))
        };
        send(reply).await?;
    }

    if let Some(joke) = fun::dad_joke(&message.content) {
        send(joke).await?;
    }
    Ok(())
}
