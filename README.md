# rust-demonzz1-events-bot

Bot do czatu Twitch napisany w Rust, obsługujący kanał `demonzz1`. Automatycznie reaguje na eventy ogłaszane przez demonzzbot (boss/ffa/heist) oraz udostępnia kilka komend czatowych.

## Funkcje

- **Auto-odpowiedzi na eventy** – nasłuchuje wiadomości od bota podanego w `BOSS_BOT_NAME` i automatycznie odpowiada:
  - `Type !boss to join!` → `!boss`
  - `Type !ffa to join!` → `!ffa`
  - `-Everyone can Join!- In order to join type !heist (amount).` → `!heist <HEIST_AMOUNT>`
- **Komendy czatowe** (prefiks ustawiany w `COMMAND_PREFIX`, domyślnie `!`):
  - `!status` – sprawdza, czy bot działa.
  - `!ustaw <liczba>` – ustawia kwotę heista (1–10000). Dostępne tylko dla konta bota.
  - `!jakiheist` – sprawdza aktualnie ustawioną kwotę heista. Dostępne tylko dla konta bota.
- **Reakcja na bany** – gdy ktoś zostanie zbanowany na stałe (`BAND_ON_PERMA = true`), bot wysyła `BAND` na czacie.
- Zmiana kwoty heista przez `!ustaw` jest trwale zapisywana do `config.toml`.

## Wymagania

- [Rust](https://www.rust-lang.org/tools/install) (edycja 2024, zainstaluj przez `rustup`)
- Konto Twitch dla bota + token OAuth (np. z [twitchapps.com/tmi](https://twitchapps.com/tmi/))

## Konfiguracja

1. Skopiuj przykładowy plik konfiguracyjny:

   ```bash
   cp config.toml.example config.toml
   ```

2. Uzupełnij `config.toml`:

   | Klucz | Opis |
   |---|---|
   | `TWITCH_USERNAME` | Nazwa konta, na które zalogowany jest bot |
   | `TWITCH_OAUTH` | Token OAuth bota |
   | `TWITCH_CHANNEL` | Nazwa kanału, na który bot dołącza |
   | `COMMAND_PREFIX` | Prefiks komend (np. `!`) |
   | `STATUS_COMMAND` | Nazwa komendy statusu (bez prefiksu) |
   | `CONNECT_MESSAGE` | Wiadomość wysyłana po połączeniu z czatem |
   | `BOSS_BOT_NAME` | Login bota, którego ogłoszenia eventów są nasłuchiwane |
   | `HEIST_AMOUNT` | Domyślna kwota heista |
   | `BAND_ON_PERMA` | Czy reagować na permanentne bany (`true`/`false`) |

   Plik `config.toml` jest ignorowany przez git (patrz `.gitignore`), więc dane logowania nie trafią do repozytorium.

## Uruchomienie

```bash
cargo run --release
```
