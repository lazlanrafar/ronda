# OAuth contract

Claude on the web and phone, and other MCP clients that cannot hold a token, connect through the browser. The result is the same kind of connection as in [mcp.md](mcp.md): a name, rights, servers and an end, and the same rules at every call. `HUB` is `TEMUKU_PUBLIC_URL`. Without it, or when it is neither https nor a loopback address, every path here answers 404.

## Rules that must hold

1. Nobody but the person at the consent page decides rights and servers. What a client asks for is shown, never preselected. The page starts with `read`.
2. A code works once, for 60 seconds, for one client, one redirect address and one PKCE verifier.
3. A redirect goes only to an address that the client registered, compared as a whole string. Until client and address are checked, errors are shown on our page and never sent on.
4. A refresh token works once. When one comes back a second time, the connection ends, the history says so and a message goes out: one of the two holders stole it.
5. Codes and tokens are stored as hashes and never appear in a log, an error or a page.

## Paths

| Path | Answer |
|---|---|
| `GET /.well-known/oauth-protected-resource/mcp` and `.../oauth-protected-resource` | `{resource: "HUB/mcp", authorization_servers: ["HUB"], scopes_supported, bearer_methods_supported: ["header"], resource_name: "Temuku"}` |
| `GET /.well-known/oauth-authorization-server` | `issuer: "HUB"`, the endpoints below, `response_types_supported: ["code"]`, `grant_types_supported: ["authorization_code", "refresh_token"]`, `code_challenge_methods_supported: ["S256"]`, `token_endpoint_auth_methods_supported: ["none"]`, `authorization_response_iss_parameter_supported: true`, `scopes_supported: ["read", "logs", "deploy", "propose"]` |
| `POST /oauth/register` | Dynamic client registration, 201 |
| `GET /oauth/authorize` | The consent page of the web app |
| `POST /oauth/token` | Code or refresh token for new tokens |
| `POST /oauth/revoke` | Ends the connection of a token. Always 200 |

A 401 of `/mcp` says `WWW-Authenticate: Bearer resource_metadata="HUB/.well-known/oauth-protected-resource/mcp", scope="read"`.

**Registration stores nothing.** The client id is `tmc_` and the base64url form of `{name, redirect_uris}`. A signature would add nothing, because anybody may register anything: the person at the consent page sees name and address and decides. Name at most 100 characters, 1 to 5 redirect addresses of at most 500 characters, `https`, or `http` on `localhost`, `127.0.0.1` or `[::1]`, without fragment and user. Only public clients: another `token_endpoint_auth_method` than `none` is answered with `none`. Documents behind a URL as client id (CIMD) are not supported yet, because the hub would have to fetch addresses that strangers choose.

**Tokens.** The access token is `tma_`, lasts 1 hour and works only at `/mcp`. The refresh token is `tmf_`, lasts 30 days without use, and never longer than the connection. `resource`, when sent, must be `HUB/mcp`, at the consent and at the token endpoint. Codes live in memory: after a restart of the hub the person connects again. Errors of the token endpoint have the form of RFC 6749 with `no-store`, at most 30 requests a minute for each client address.

## Consent

The web app shows `/oauth/authorize` after login, also with two-step login, and asks the hub. It sends the query as it came, without the `?`.

| Method and path | Body | Result |
|---|---|---|
| `POST /api/oauth/check` | `{query: string}` | `Consent`, or 400 with a sentence for the page |
| `POST /api/oauth/approve` | `{query, name, rights, servers: string[] \| null, days}` | `{redirect: string}` with `code`, `state`, `iss` |
| `POST /api/oauth/deny` | `{query}` | `{redirect: string}` with `error=access_denied`, `state`, `iss` |

```ts
type Consent = { client: string; address: string; asks: Right[]; loopback: boolean }
  // client: chosen by the client, foreign text. address: the host the person goes back to
```

The browser goes to `redirect` itself. The connection is made when the code is exchanged, so a code nobody uses leaves nothing behind. `Connection` gets `kind: 'token' | 'oauth'`, and `client`, for the second kind name and address in one text such as `Claude (claude.ai)`.

## Web

One page without side bar: who asks (as foreign text, with the warning that anybody can choose this name), where the person goes back to, as which user they are logged in, the name of the connection, rights, servers and end as on the page AI agents, Deny and Allow. For an address outside `claude.ai`, `claude.com` and this computer a line asks to check it. Allow is not the default focus. The page AI agents explains how to connect claude.ai: the address `HUB/mcp` under connectors.
