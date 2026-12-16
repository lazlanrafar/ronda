# Ronda

A light monitor for your Linux servers. It shows how much CPU, RAM and SSD is left on each VPS, and what is using the rest.

![All servers with their use over 24 hours](docs/images/servers.jpg)

- One hub, one small agent per server. Adding a server is one command.
- Usage per Coolify project and app, container, systemd service and process.
- What fills the SSD: images, volumes, build cache, logs and folders.
- Which of those grew this week, and when the SSD will be full at that pace.
- Live numbers every second while you look, every 10 seconds otherwise.
- Invite people to look at chosen servers or groups of servers, read only.
- 30 days of history. Alerts to Telegram, Discord, Slack or any webhook, also when a Coolify app stops.

In our test (arm64, 10 containers) the agent took about 2 MB of RAM and 0.1% of one core, or 0.6% while somebody looked. A hub with 50 servers took 13 MB and 4% of one core with five pages open.

![Use per Coolify project and app](docs/images/apps.jpg)

## Install the hub

The hub needs an https address. Pick one way. A proxy in front must allow WebSockets for the live numbers; Traefik (Coolify) and Caddy do by default.

**Coolify.** Add a Docker image resource:

| Setting | Value |
|---|---|
| Image | `ghcr.io/lazlanrafar/ronda:latest` |
| Port | `8090` |
| Volume | `/data` |
| Domain | your address |
| Environment | `RONDA_PUBLIC_URL=https://ronda.example.com` |

**Docker Compose.** With [docker-compose.yml](docker-compose.yml):

```sh
RONDA_PUBLIC_URL=https://ronda.example.com docker compose up -d
```

**Without Docker**, on Ubuntu or Debian:

```sh
curl -fsSL https://github.com/lazlanrafar/ronda/releases/latest/download/install-hub.sh | sudo sh -s -- --url https://ronda.example.com
```

The last two listen on `127.0.0.1:8090` and need an https proxy in front. With Caddy, this is the whole configuration:

```
ronda.example.com {
	reverse_proxy 127.0.0.1:8090
}
```

Then open the address **right away** and create your account: the first visitor becomes the admin. If somebody else was faster, delete the hub's data and start again. Turn on two-step login under **Account** (your name at the bottom of the menu).

## Add a server

Open the server menu, choose **Add server** and run the command it shows on that server. The agent connects out to the hub, so the server opens no port. It supports Ubuntu and Debian on amd64 and arm64. Docker and Coolify are optional.

## Users

An admin sees and changes everything. A viewer reads the servers you share with them, and nothing else. Share single servers, or put servers in a group under **Groups** and share that.

Under **Users**, choose **Invite**, then send the link yourself: Ronda sends no email. The link works once, for 7 days. If somebody forgets their password, make a reset link there.

Alerts go to the one Telegram chat or webhook of the hub. Viewers see the alerts of their servers in Ronda.

## Alerts

Ronda sends one message when an alert opens and one when it ends. The limits are 90% CPU for 10 minutes, 90% RAM for 2 minutes, 85% SSD and 2 minutes offline. Change them per server under **Server settings**. It also warns when the SSD will be full within 7 days.

**Apps that stop.** Coolify apps are watched by themselves after 30 minutes. Ronda tells you when one is gone for 5 minutes, so a normal deploy stays silent. Turn watching on or off per app, container or service under **Apps and processes**.

**Maintenance.** Mute one server or all of them for a while. Alerts are still logged, and those still open are sent when the mute ends.

**Discord, Slack and others.** Enter a webhook address under **Hub settings**. Discord and Slack addresses work as they are, others get JSON ([format](docs/contract.md#rules)).

**Telegram:**

1. In Telegram, send `/newbot` to @BotFather and copy the token.
2. Send any message to your new bot.
3. Open `https://api.telegram.org/bot<TOKEN>/getUpdates` and copy the number at `chat`, `id`.
4. Enter both under **Hub settings**, save, and send a test message.

When the hub's own server goes down, its alerts stop too. Create a check at a service such as Healthchecks.io and enter its ping URL under **Hub settings**. That service then tells you.

## Update and remove

| | Update | Remove |
|---|---|---|
| Hub in Docker | pull the new image and start it again | remove the container and the volume |
| Hub without Docker | run `install-hub.sh` again, without options | the same script with `--uninstall`; data stays in `/var/lib/ronda` |
| Agent | run `install.sh` from the hub again, without options | the same script with `--uninstall`, then delete the server in the hub |

From 0.3 or older: your account is now called `admin`. Log in with that name and your old password, and change the name under **Account**.

Back up the hub's data before you update it: an older hub cannot open the data of a newer one. Stop the hub, then copy the volume or `/var/lib/ronda`.

Update the hub first. It marks agents that are behind. The agent script is at `https://ronda.example.com/install.sh`:

```sh
curl -fsSL https://ronda.example.com/install.sh | sudo sh
```

## Forgot the password

Ask an admin for a reset link. The only admin can do it on the hub's server. This sets a new password, turns two-step login off and ends your sessions. With several admins, add your username at the end.

```sh
docker exec -i CONTAINER /ronda-hub reset-password
sudo runuser -u ronda -- env RONDA_DATA_DIR=/var/lib/ronda ronda-hub reset-password
```

## Security

- The hub cannot run anything on your servers. Agents open a WebSocket to it for the live numbers, and the only words they accept there are "fast" and "normal". On anything else they hang up. The install command does trust the hub, because it downloads the agent from it.
- The agent runs as root, because Docker access and folder sizes need it. Its systemd unit blocks direct writes to the file system, but access to the Docker socket still equals root. The agent only sends read requests to it.
- Each server has its own token, which you can rotate. Processes are reported by name, never with arguments.
- Passwords are stored as argon2id hashes, and session, invitation and agent tokens as SHA-256 hashes.
- Failed logins are limited. A browser you logged in with before keeps its own limit, so an attack does not lock you out of it. From a new browser, restart the hub to clear the limit.

## Develop

Run `scripts/check.sh` before a push: it lints, tests and builds everything. It needs Rust, bun and Docker.

For the UI, in `web`: `bun install`, then `PORT=8099 bun mock.ts` for made-up data and `bun run dev` in a second terminal. The API is in [docs/contract.md](docs/contract.md).

MIT licensed.
