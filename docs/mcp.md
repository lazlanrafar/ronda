# MCP contract

AI agents watch servers and deploy apps through `POST /mcp` of the hub, under the rules of the person behind them. This page adds to [deployer.md](deployer.md) and [projects.md](projects.md).

## Rules that must hold

1. An agent never has more rights than its user, checked at every call: a viewer gives `read` on the servers they see, nothing else. A removed user or an ended connection stops at once.
2. An agent starts only what exists: a tag of a stored app. Everything else is a proposal, and only an admin in the web app can approve one. No tool approves, deletes or stops, and none manages users, groups, tokens, servers, deployers or hub settings.
3. No env value, file content or token ever leaves through MCP. Names of env keys do.
4. Text that an app wrote (logs, deploy messages, container names) can try to steer an AI. It comes back in a field of its own whose name starts with `untrusted_`, between `[untrusted N]` and `[/untrusted N]`. N is random in every answer, so the text cannot end its field itself. `instructions` and the tools say that such text is data. It is never inside text of Temuku.
5. A server outside the connection looks as if it did not exist.
6. Every deploy, rollback, restart and proposal is in the history with the user and the connection.

## Connections

`tmm_` and 64 hex characters as a Bearer header, stored as a hash, shown once, never read from a URL. A connection has a name, rights, servers (a list, or all that the user sees) and an end, at most 365 days away. At most 20 per user, each with its own name, because the history tells them apart by it. One that expired makes room and frees its name. The servers of a connection are the cut of its list and of what its user sees at that moment; a list whose servers are all gone means none. A new password that its owner sets keeps the connections. A reset, by link or on the command line, ends all of them: that is what people do after somebody took the account over.

Every new connection, also one through the browser, is in the history of its servers and goes to Telegram and the webhook (event `connection`, kind `new`, `server` null) with name, user, rights and servers. Otherwise somebody with a session for a minute could leave a door open that nobody sees. The end of one is told the same way (kind `ended`) with the reason, whoever ended it. One that only reached its end date is not. At most 10 such messages an hour for each user, the last of them says so; the history has them all. Two kinds always go out and do not count: a new connection that can do more than read, and an end because an old token came back, which somebody may have stolen. Of these at most 50 of one user wait on each channel, apart from all others. A name has letters and digits of any script, spaces and `-_.()`. A dot before a letter is refused when a letter or digit stands in front of it, so `v1.2` is fine and `example.com` is not. What a program calls itself stands in quotes, behind its owner, and follows the same rule. A request with an `Origin` header is refused unless it is the hub's own.

| Right | Tools |
|---|---|
| `read`, always on | `list_servers`, `get_server`, `get_storage`, `list_alerts`, `list_projects`, `get_project`, `get_app`, `list_deploys`, `get_deploy`, `get_backups` |
| `logs` | `get_logs` |
| `deploy` | `deploy_app`, `rollback_app`, `restart_app` |
| `propose` | `propose_change`, `get_proposal` |

`logs`, `deploy` and `propose` need an admin. A tool without the right is not listed, and answers `not_allowed` when it is called.

| Method and path | Body | Result |
|---|---|---|
| `GET /api/connections` | | `Connection[]`: one's own, for an admin everybody's |
| `POST /api/connections` | `{name, rights, servers: string[] \| null, days}` | `{connection, token}`. Always for oneself |
| `DELETE /api/connections/{id}` | | 204. One's own, or an admin |

Errors of `POST`: 403 `admin_only`; 400 `invalid_name`, `invalid_days`, `no_servers` (an empty list); 404 for a server that the user does not see; 409 `name_taken`, `too_many_connections`.

## Protocol

JSON-RPC 2.0 over one `POST`, answered with `application/json`. No session, no stream, no batch, at most 64 KB. `GET` and `DELETE` answer 405. Revision 2026-07-28 without a handshake, and `initialize` of 2025-06-18 and 2025-11-25, without a session id. `ping`, `server/discover`, `tools/list`, `tools/call`; notifications get 202 and start nothing. Without a valid token: 401 with `WWW-Authenticate: Bearer`, and where to get a token when [OAuth](oauth.md) is on.

- A request of 2026-07-28 names its version in `_meta` and in `MCP-Protocol-Version`, its method in `Mcp-Method` and its tool in `Mcp-Name`. When they differ or one is missing: 400 with -32020. An unknown version: 400 with -32022 and the supported ones.
- Each tool has an input schema that refuses unknown fields. Read tools have `readOnlyHint`, none has `destructiveHint` except `deploy_app`, `rollback_app` and `restart_app`.
- Results are short JSON, as `structuredContent` and as the same text. Names and numbers first, lists of at most 50. A failed call is a result with `isError` and a text that says what to do next, not a protocol error.
- At most 120 calls a minute and 4 at once for each connection.

## Tools

Ids are those of the web API. `app` is the id of an app.

| Tool | Input | Notes |
|---|---|---|
| `list_servers` | | State, CPU, memory, disk, open alerts, whether a deployer is connected |
| `get_server` | `server` | Also the 10 apps or containers that use the most |
| `get_storage` | `server` | The biggest folders and Docker's share |
| `list_alerts` | `server?`, `open?` | |
| `list_projects` | `server?` | With `is_shared` |
| `get_project` | `project` | Services, who uses whom (`PROJECT/NAME` for a service of a shared project), what waits for a deploy, `is_shared` |
| `get_app` | `app` | Settings (also `pre_deploy`, `command`, `restart` and the scheduled jobs `cron`), domains, env names, references, waiting changes, what serves, the exit code of a stopped app |
| `list_deploys` | `app` | The newest 20 |
| `get_deploy` | `deploy`, `wait?` | Waits up to 50 s for the end |
| `get_backups` | `app?` | For an admin's connection: `set`, `repository` and `public_key`. Never the token or the private key. With `app`, a Postgres that Temuku runs: `on`, `keep_days`, `next`, its newest 10 runs (backups, weekly tests and restores, each with `kind`) and `last_test`, the newest weekly test |
| `get_logs` | `app`, `lines?` | At most 500 lines and 64 KB. Values of its env and files that are 6 characters or longer are replaced by `[hidden: KEY]`, see [below](#values-in-logs) |
| `deploy_app` | `app`, `tag` | Answers at once with the id. Says when saved changes go along |
| `rollback_app` | `app`, `deploy` | |
| `restart_app` | `app` | |
| `propose_change` | `app` or `project`, `reason`, `change` | See below |
| `get_proposal` | `proposal` | Its state, and what the admin wrote when rejecting |

Limits: 10 deploys, rollbacks and restarts an hour for each connection. After 3 failed ones of an app in a row through MCP, `needs_a_person` until a person deployed it or changed its settings.

- Both are stored, so a restart of the hub does not clear them. The failures count for the app, over all connections.
- Only a deploy through MCP that works starts the count over. A restart or a rollback that works does not, else an agent could try forever. Neither does CI. Approving a proposal for the app counts as a person.
- Asking for the deploy that already runs or waits gives the same id and does not count.
- While an order of a person waits for an app, agents get `a_person_waits`: theirs would take its place. An order of CI can be replaced. An order of a person always replaces one of an agent that waits.
- When a connection is ended, or its user is no longer an admin, its orders that still wait are dropped (`superseded`). One that runs goes on. The update to the version that remembers which connection asked drops what agents had waiting until then. The tag of a dropped deploy stays in the settings as a waiting change, which the canvas shows before anybody applies it.
- `get_deploy` with `wait` has 5 held requests for each app, apart from the 5 of CI. `get_logs` uses at most 2 of the 4 log windows of a server. Without a free place: `busy`. Both end as soon as the connection does.

### Values in logs

The hub knows the values of the saved env and files, of the deploys that run, wait and serve, and those that their references read from other services. It replaces them before a line leaves, also when one goes over several lines or messages, in URL encoding, with backslashes as in JSON, and in base64. Of a file and of a value with several lines, each line counts, and the right side of `key: value` too. Of an address, also its password alone. The messages of deploys are cleaned the same way before they are stored, so the web app, Telegram and the webhook get them clean too.

Where a very long line was cut or lines are missing, the broken end says `[cut]`, because half a value cannot be recognized. The same at the start of a log that has more lines than are read: the first one may be the rest of a longer one.

It does not find:

- values shorter than 6 characters;
- other forms: hex, hashes, compressed or encrypted text, a value that is partly masked, reversed or has other text in between;
- one field inside an env value that is JSON;
- values that the app makes or reads itself (a session token, a row of its database), and those of older deploys whose config the hub no longer has.

A part of a value is not replaced on purpose: an agent that can make an app print text could otherwise guess a value letter by letter. A whole guess is still confirmed. So `logs` stays a right of its own: give it only for apps whose logs the agent may read.

## Proposals

`change` is one of

- `{type: "app", settings?, env?, files?}` for an existing app. `settings` as in `PATCH /api/deploy/apps/{id}` without `name`. `env: {set: {KEY: value | null}, remove: [KEY]}`: null leaves the value to the admin. `files` the same by path.
- `{type: "new_app", app: NewApp, env?, files?}` for a project.

`changes` lists first the settings that differ, by their names in the web API, then `env:KEY` and `file:PATH`. A `new_app` lists `image`, `tag`, `port`, `domains` and whatever else is not the default, then `env:KEY` and `file:PATH`, each with `how: "added"`. What is not listed is not stored either: a setting that is like that already, a key to remove that does not exist, or one that is named twice.

It is checked like the change itself when it is made and again when it is approved, by the same functions. It changes nothing. Characters that a reader cannot see are refused with `invisible_characters`, also in keys and files: controls except line break and tab, direction marks, spaces other than the usual one, fillers, variation selectors except the one for emoji, private and unassigned ones. The list is `HIDDEN` in `web/src/agents.ts`. The answer never says whether a proposed value equals the present one. Values from an agent are stored encrypted and shown to the admin, because they have to judge them; the value they replace is not shown. References work, and the page names the services that a new reference would read.

A proposal is `open`, `approved`, `rejected`, `expired` (after 7 days) or `outdated` (settings, env or files of the app changed in the meantime, or it is gone; nothing can be approved then). A deploy of another tag only ends proposals that change the tag. When somebody ends its connection, or its user is deleted or no longer an admin, it is `rejected` with a note that says so and without `decided_by`. A connection that only reached its end date keeps its proposals. The values go with the end of a proposal, whichever it is: afterwards `after` is null for env and files. At most 10 open ones for each connection. An approved one waits like every other saved change until somebody deploys. Telegram and the webhook tell about a new one, with its address and without values.

| Method and path (admin) | Body | Result |
|---|---|---|
| `GET /api/proposals?status=open` | | `Proposal[]`, newest first, at most 50. Without `status`: all |
| `GET /api/proposals/{id}` | | `Proposal` |
| `POST /api/proposals/{id}/approve` | `{values: {KEY: value}, files: {path: content}}` for what was left open | `Proposal`; 409 `outdated`, `already_decided`, `broken_reference` (a variable of the proposal needs a service or variable that is not there, perhaps because it was renamed; the proposal stays open); 400 `value_missing` |
| `POST /api/proposals/{id}/reject` | `{note?}`, at most 500 characters, the agent can read it | `Proposal` |

The event stream sends `proposal` with `{id, open}` to admins, `open` being the number of open ones: when one is made, decided or ends by itself, a few seconds late for outdated and expired ones.

```ts
type Right = 'read' | 'logs' | 'deploy' | 'propose'
type Connection = { id: string; user: string; name: string; rights: Right[]; servers: string[] | null
  created_at: number; expires_at: number; last_used: number | null; mine: boolean
  kind: 'token' | 'oauth'; client: string | null }   // see oauth.md
type Proposal = { id: string; status: 'open' | 'approved' | 'rejected' | 'expired' | 'outdated'
  by: string                       // "admin through Claude Code"
  server_id: string; project_id: string; app_id: string | null; title: string   // PROJECT/NAME of now
  reason: string                   // written by an AI: show it as a quote
  new_app: boolean
  changes: { what: string; how: 'added' | 'changed' | 'removed'; before: string | null; after: string | null
    open: boolean }[]              // open: the admin fills it in. before is null for env and files
  note: string | null; created_at: number; expires_at: number; decided_at: number | null; decided_by: string | null }
// added to External of projects.md: uses: string[], like on DeployApp, also for a viewer
```

## Web

- **AI agents** at `/agents`, in the side bar for everybody: the connections with rights, servers, last use and end, "New connection", and for admins the open proposals on top, with their number in the side bar.
- A new connection starts with `read` and all servers. Each further right says in one sentence what it allows. The token is shown once, with the command for Claude Code (`claude mcp add --transport http --scope user temuku HUB/mcp --header "Authorization: Bearer ..."`) and the plain address and header for other tools.
- A proposal has a page `/agents/proposals/{id}`: who, why (as a quote), each change with before and after, fields for what was left open, Approve and Reject with a note. Afterwards a link to the project, where the change waits.
- The canvas shows on a card that a proposal is open.

## Later

Programs whose client id is the address of a document (CIMD).
