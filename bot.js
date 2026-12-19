// Kaichi: a small Discord bot (discord.js v14).
const fs = require('fs');
const path = require('path');
const {
  Client,
  Events,
  GatewayIntentBits,
  Partials,
} = require('discord.js');

const config = loadConfig();
const SCOREBOARD = path.join(__dirname, 'scoreboard.json');
const OWNER_ID = '185596219865825290';
const MAX_DICE = 100;
const MAX_SIDES = 1000;
const debug = false;

// Never let echoed user text ping @everyone, roles or users.
const NO_PINGS = {allowedMentions: {parse: []}};

/**
 * Reads the token and prefix from env vars (for hosting) or config.json.
 * @return {{token: string, prefix: string}}
 */
function loadConfig() {
  let file = {};
  try {
    file = require('./config.json');
  } catch {
    // no config.json: rely on environment variables
  }
  const token = process.env.DISCORD_TOKEN || file.token;
  const prefix = process.env.BOT_PREFIX || file.prefix || '!';
  if (!token) {
    console.error('No token: set DISCORD_TOKEN or add config.json');
    process.exit(1);
  }
  return {token, prefix};
}

/**
 * Returns a random integer between min and max, both inclusive.
 * @param {number} max
 * @param {number} min
 * @return {number}
 */
function diceRoll(max, min = 1) {
  min = Math.ceil(min);
  max = Math.floor(max);
  return Math.floor(Math.random() * (max - min + 1)) + min;
}

const readScores = () => {
  try {
    return JSON.parse(fs.readFileSync(SCOREBOARD, 'utf8'));
  } catch {
    return {};
  }
};

const writeScores = (scores) => {
  fs.writeFileSync(SCOREBOARD, JSON.stringify(scores, null, 2));
};

// Matches a shared Wordle result, e.g. "Wordle 1,234 4/6" or "Wordle 950 X/6".
const WORDLE_RE = /^Wordle\s+[\d,]+\s+([1-6X])\/6/i;

const trackScore = (message) => {
  const match = message.content.match(WORDLE_RE);
  if (!match) return;
  const result = match[1].toUpperCase();
  // 1 guess = 6 points ... 6 guesses = 1 point, a fail = 0.
  const score = result === 'X' ? 0 : 7 - Number(result);
  const user = message.author.username;
  console.log(`logging score from ${user}: ${match[0]}`);

  const scores = readScores();
  scores[user] = (scores[user] || 0) + score;
  writeScores(scores);
};

const printScore = async (message) => {
  const entries = Object.entries(readScores())
      .sort((a, b) => b[1] - a[1]);
  if (entries.length === 0) {
    await message.channel.send('No scores yet!');
    return;
  }
  const lines = entries.map(([user, score]) => `${user}: ${score}`);
  await message.channel.send({content: lines.join('\n'), ...NO_PINGS});
};

const rollDice = async (message, spec) => {
  const match = /^(\d*)d(\d+)$/i.exec(spec || '');
  if (!match) {
    await message.reply(`Usage: ${config.prefix}r 2d6`);
    return;
  }
  const num = match[1] === '' ? 1 : Number(match[1]);
  const sides = Number(match[2]);
  if (num < 1 || num > MAX_DICE || sides < 1 || sides > MAX_SIDES) {
    await message.reply(
        `Up to ${MAX_DICE} dice with up to ${MAX_SIDES} sides, please.`);
    return;
  }
  const results = Array.from({length: num}, () => diceRoll(sides));
  const sum = results.reduce((a, b) => a + b, 0);
  await message.channel.send(`${results.join(' + ')} = ${sum}`);
};

const bot = new Client({
  intents: [
    GatewayIntentBits.Guilds,
    GatewayIntentBits.GuildMessages,
    GatewayIntentBits.DirectMessages,
    // Privileged: enable "Message Content Intent" in the Developer Portal.
    GatewayIntentBits.MessageContent,
  ],
  partials: [Partials.Channel], // needed to receive DMs
});

bot.once(Events.ClientReady, (client) => {
  console.log(`Logged in as ${client.user.tag}, ` +
    `in ${client.guilds.cache.size} guilds.`);
  client.user.setActivity('*hacker voice* im in');

  console.log('Servers:');
  client.guilds.cache.forEach((guild) => {
    console.log(` - ${guild.name}`);
  });
});

bot.on(Events.GuildCreate, (guild) => {
  console.log(`New guild joined: ${guild.name} (id: ${guild.id}). ` +
    `This guild has ${guild.memberCount} members!`);
  bot.user.setActivity(`Serving ${bot.guilds.cache.size} servers`);
});

bot.on(Events.GuildDelete, (guild) => {
  console.log(`I have been removed from: ${guild.name} (id: ${guild.id})`);
  bot.user.setActivity(`Serving ${bot.guilds.cache.size} servers`);
});

// Grows each time someone mentions the bot with a message: ":3???"
let owomentions = 0;

// "i'm hungry" -> "Hi hungry, I'm dad!". Whole word only, so "time" or
// "swimming" don't trigger it.
const DAD_RE = /\bi'?m\s+(.+)/i;

const handleMessage = async (message) => {
  // Ignore other bots and self
  if (message.author.bot) return;

  if (debug) console.log(`raw message: <${message.content}>`);

  if (WORDLE_RE.test(message.content)) {
    trackScore(message);
  }

  // owo message to respond to a mention
  if (message.mentions.users.has(bot.user.id)) {
    if (message.content.trim().split(/\s+/).length === 1) {
      await message.channel.send('(ㅇㅅㅇ )?! he-hewwo?');
    } else {
      owomentions++;
      await message.channel.send(':3' + '?'.repeat(Math.min(owomentions, 50)));
    }
  }

  const dad = DAD_RE.exec(message.content);
  if (dad) {
    await message.channel.send({
      content: `Hi ${dad[1].slice(0, 200)}, I'm dad!`,
      ...NO_PINGS,
    });
  }

  if (!message.content.startsWith(config.prefix)) return;

  // "!say Is this the real life?" -> command "say", args ["Is", "this", ...]
  const args = message.content.slice(config.prefix.length).trim().split(/ +/);
  const command = args.shift().toLowerCase();
  if (debug) console.log(`command: ${command}; args: ${args}`);

  switch (command) {
    case 'ping': {
      const m = await message.channel.send('Ping?');
      await m.edit(`Pong! Latency is ` +
        `${m.createdTimestamp - message.createdTimestamp}ms. ` +
        `API Latency is ${Math.round(bot.ws.ping)}ms`);
      break;
    }
    case 'say': {
      const sayMessage = args.join(' ');
      if (!sayMessage) return;
      message.delete().catch(() => {});
      await message.channel.send({content: sayMessage, ...NO_PINGS});
      break;
    }
    case 'score':
      await printScore(message);
      break;
    case 'clearscore':
      if (message.author.id === OWNER_ID) {
        writeScores({});
        await message.react('👍');
      }
      break;
    case 'r':
      await rollDice(message, args[0]);
      break;
  }
};

bot.on(Events.MessageCreate, (message) => {
  handleMessage(message).catch((err) => {
    console.error('Error handling message:', err);
  });
});

bot.on(Events.Error, (err) => console.error('Client error:', err));

bot.login(config.token);
