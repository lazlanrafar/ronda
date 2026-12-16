# Ronda

A light monitor for your Linux servers. It shows how much CPU, RAM and SSD is left on each VPS, and what is using the rest.

- One hub, one small agent per server. Adding a server is one command.
- Usage per Coolify project and app, container, systemd service and process.
- What fills the SSD: images, volumes, build cache, logs and folders.
- 30 days of history and Telegram alerts.

Docker and Coolify are optional. The agent supports Ubuntu and Debian on amd64 and arm64.

## Install the hub

**Coolify:** add a Docker image resource with `ghcr.io/lazlanrafar/ronda:latest`, port `8090`, a volume on `/data`, your domain, and `RONDA_PUBLIC_URL=https://your-domain`.

**Docker Compose:** `RONDA_PUBLIC_URL=https://your-domain docker compose up -d`, then point an https proxy at port 8090.

Open the hub and enter the setup code from its log.

## Add a server

Choose **Add server** in the hub and run the command it shows on that server. The agent connects out to the hub, so the server opens no port. Run the same command again to update.

Remove it with `curl -fsSL https://your-hub/install.sh | sudo sh -s -- --uninstall`.

## Security

- Data goes from agent to hub only. The hub cannot run anything on your servers. The install command does trust the hub, because it downloads the agent from it.
- The agent runs as root, because Docker access and folder sizes need it. Its systemd unit blocks direct writes to the file system, but access to the Docker socket still equals root. The agent only sends read requests to it.
- Each server has its own token, which you can rotate. Processes are reported by name, never with arguments.
- Protect the hub with TOTP, under Settings.
- Failed logins are limited. A browser that logged in before keeps its own limit, so an attack does not lock you out of it. From a new browser, restart the hub to clear the limit.
- Forgot the password? Run `ronda-hub reset-password` in the hub and type a new one. This also turns TOTP off.

If the hub's server goes down, so do its alerts. Set a ping URL from a service such as Healthchecks.io under Settings to hear about that.

## Develop

Run `scripts/check.sh` before a push: it lints, tests and builds everything. For the UI, in `web`: `bun install`, `bun run dev`. The API is in [docs/contract.md](docs/contract.md).

MIT licensed.
