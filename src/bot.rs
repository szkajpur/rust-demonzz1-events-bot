use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use colored::Colorize;
use tokio::sync::{mpsc, Mutex};
use twitch_irc::login::StaticLoginCredentials;
use twitch_irc::message::{ClearChatAction, ClearChatMessage, PrivmsgMessage, ServerMessage};
use twitch_irc::{SecureTCPTransport, TwitchIRCClient};

use crate::config::{self, Config};

type Client = TwitchIRCClient<SecureTCPTransport, StaticLoginCredentials>;
type CommandFuture = Pin<Box<dyn Future<Output = ()> + Send>>;
/// A registered user command. To add a new one, write an `async fn` handler below and
/// register it in `build_commands`.
type CommandHandler = fn(Arc<BotState>, PrivmsgMessage, Vec<String>) -> CommandFuture;

pub struct BotState {
    config: Mutex<Config>,
    config_path: PathBuf,
    client: Client,
    commands: HashMap<String, CommandHandler>,
    /// The bot's own login name, fixed at startup. Owner-gated commands only trust this account.
    bot_username: String,
}

impl BotState {
    pub fn new(config: Config, config_path: PathBuf, client: Client) -> Arc<BotState> {
        let bot_username = config.twitch_username.to_lowercase();
        let commands = build_commands(&config.status_command);
        Arc::new(BotState {
            config: Mutex::new(config),
            config_path,
            client,
            commands,
            bot_username,
        })
    }

    pub fn join(&self, channel: String) -> Result<(), twitch_irc::validate::Error> {
        self.client.join(channel)
    }
}

fn build_commands(status_command: &str) -> HashMap<String, CommandHandler> {
    let mut commands: HashMap<String, CommandHandler> = HashMap::new();
    commands.insert(
        status_command.to_lowercase(),
        (|bot, msg, args| Box::pin(handle_status_command(bot, msg, args))) as CommandHandler,
    );
    commands.insert(
        "ustaw".to_string(),
        (|bot, msg, args| Box::pin(handle_set_heist_command(bot, msg, args))) as CommandHandler,
    );
    commands.insert(
        "jakiheist".to_string(),
        (|bot, msg, args| Box::pin(handle_check_heist_command(bot, msg, args))) as CommandHandler,
    );
    commands
}

/// Consumes incoming Twitch messages until the connection closes. Boss-bot replies and user
/// commands are dispatched onto their own tasks so a slow handler can't stall the read loop.
pub async fn run(bot: Arc<BotState>, mut incoming_messages: mpsc::UnboundedReceiver<ServerMessage>) {
    while let Some(message) = incoming_messages.recv().await {
        match message {
            ServerMessage::Join(join) if join.user_login.eq_ignore_ascii_case(&bot.bot_username) => {
                println!(
                    "{}",
                    format!("Successfully connected to Twitch channel: {}", join.channel_login)
                        .green()
                );
                let connect_message = bot.config.lock().await.connect_message.clone();
                say(&bot, &join.channel_login, &connect_message).await;
            }
            ServerMessage::Privmsg(msg) => {
                tokio::spawn(handle_message(bot.clone(), msg));
            }
            ServerMessage::ClearChat(msg) => {
                let bot = bot.clone();
                tokio::spawn(async move { handle_clear_chat(&bot, msg).await });
            }
            ServerMessage::Notice(notice) => {
                println!("{}", format!("NOTICE: {}", notice.message_text).yellow());
            }
            _ => {}
        }
    }

    println!("{}", "Client closed".red());
}

async fn handle_message(bot: Arc<BotState>, msg: PrivmsgMessage) {
    let (boss_bot_name, prefix) = {
        let cfg = bot.config.lock().await;
        (cfg.boss_bot_name.clone(), cfg.command_prefix.clone())
    };

    if msg.sender.login.eq_ignore_ascii_case(&boss_bot_name) {
        handle_boss_bot_message(&bot, &msg.message_text, &msg.channel_login).await;
    } else if msg.message_text.starts_with(&prefix) {
        handle_command(bot.clone(), msg, &prefix).await;
    }
}

/// Auto-replies to another bot's boss/ffa/heist event announcements. Each trigger is matched
/// as a substring of the announcement; the heist reply reads the live configured amount.
async fn handle_boss_bot_message(bot: &Arc<BotState>, message: &str, channel: &str) {
    let heist_amount = bot.config.lock().await.heist_amount;
    let responses: [(&str, String); 3] = [
        ("Type !boss to join!", "!boss".to_string()),
        ("Type !ffa to join!", "!ffa".to_string()),
        (
            "-Everyone can Join!- In order to join type !heist (amount).",
            format!("!heist {heist_amount}"),
        ),
    ];

    for (trigger, response) in &responses {
        if message.contains(trigger) {
            say(bot, channel, response).await;
            break;
        }
    }
}

async fn handle_command(bot: Arc<BotState>, msg: PrivmsgMessage, prefix: &str) {
    let rest = msg.message_text[prefix.len()..].trim();
    let mut parts = rest.split_whitespace();
    let Some(command) = parts.next() else {
        return;
    };
    let command = command.to_lowercase();
    let args: Vec<String> = parts.map(str::to_string).collect();

    if let Some(handler) = bot.commands.get(&command).copied() {
        handler(bot, msg, args).await;
    }
}

async fn handle_status_command(bot: Arc<BotState>, msg: PrivmsgMessage, _args: Vec<String>) {
    say(
        &bot,
        &msg.channel_login,
        &format!("@{}, Bot działa prawidłowo ;)", msg.sender.login),
    )
    .await;
    log_message(&msg.channel_login, &msg.sender.login, &msg.message_text);
}

async fn handle_set_heist_command(bot: Arc<BotState>, msg: PrivmsgMessage, args: Vec<String>) {
    if !is_owner(&bot, &msg.sender.login) {
        return;
    }

    let heist = args
        .first()
        .and_then(|a| a.parse::<i64>().ok())
        .filter(|&n| n > 0 && n <= 10_000)
        .map(|n| n as u32);

    let Some(heist) = heist else {
        say(
            &bot,
            &msg.channel_login,
            &format!("@{}, Podaj liczbę od 1 do max 10k!", msg.sender.login),
        )
        .await;
        return;
    };

    match config::persist_heist_amount(&bot.config_path, heist) {
        Ok(()) => {
            bot.config.lock().await.heist_amount = heist;
            say(
                &bot,
                &msg.channel_login,
                &format!("@{}, Pomyślnie zmieniono ilość heista na {heist}!", msg.sender.login),
            )
            .await;
            log_message(&msg.channel_login, &msg.sender.login, &msg.message_text);
            println!(
                "{}",
                format!("Successfully updated HEIST_AMOUNT to {heist} in config.toml file").green()
            );
        }
        Err(e) => {
            say(
                &bot,
                &msg.channel_login,
                &format!("@{}, Wystąpił błąd podczas aktualizacji wartości heist!", msg.sender.login),
            )
            .await;
            eprintln!("{}", format!("Error updating heist amount: {e}").red());
        }
    }
}

async fn handle_check_heist_command(bot: Arc<BotState>, msg: PrivmsgMessage, _args: Vec<String>) {
    if !is_owner(&bot, &msg.sender.login) {
        return;
    }

    let heist = bot.config.lock().await.heist_amount;
    say(
        &bot,
        &msg.channel_login,
        &format!("@{}, Masz aktualnie ustawione {heist} heista ;)", msg.sender.login),
    )
    .await;
    log_message(&msg.channel_login, &msg.sender.login, &msg.message_text);
}

async fn handle_clear_chat(bot: &Arc<BotState>, msg: ClearChatMessage) {
    if let ClearChatAction::UserBanned { .. } = msg.action {
        let band_on_perma = bot.config.lock().await.band_on_perma;
        if band_on_perma {
            say(bot, &msg.channel_login, "BAND").await;
        }
    }
}

/// Owner-gated commands trust only the account the bot itself is logged in as — not a
/// configurable "channel owner".
fn is_owner(bot: &BotState, sender_login: &str) -> bool {
    sender_login.eq_ignore_ascii_case(&bot.bot_username)
}

async fn say(bot: &BotState, channel: &str, message: &str) {
    if let Err(e) = bot.client.say(channel.to_string(), message.to_string()).await {
        eprintln!("{}", format!("Failed to send message: {e}").red());
    }
}

fn log_message(channel: &str, username: &str, message: &str) {
    println!(
        "{}{}{}",
        format!("#{channel} ").cyan(),
        format!("{username} -> ").yellow(),
        message.green()
    );
}
