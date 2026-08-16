mod bot;
mod config;

use colored::Colorize;
use twitch_irc::login::StaticLoginCredentials;
use twitch_irc::{ClientConfig, SecureTCPTransport, TwitchIRCClient};

use bot::BotState;
use config::Config;

#[tokio::main]
async fn main() {
    let config_path = config::default_config_path();
    let cfg = match Config::load(&config_path) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("{}", e.red());
            std::process::exit(1);
        }
    };

    let channel = cfg.twitch_channel.clone();
    let login_credentials =
        StaticLoginCredentials::new(cfg.twitch_username.clone(), Some(cfg.twitch_oauth.clone()));
    let client_config = ClientConfig::new_simple(login_credentials);
    let (incoming_messages, client) =
        TwitchIRCClient::<SecureTCPTransport, StaticLoginCredentials>::new(client_config);

    let bot = BotState::new(cfg, config_path, client);

    println!("{}", "Connecting to Twitch...".blue());

    if let Err(e) = bot.join(channel.clone()) {
        eprintln!("{}", format!("Failed to join channel {channel}: {e}").red());
        std::process::exit(1);
    }

    bot::run(bot, incoming_messages).await;
}
