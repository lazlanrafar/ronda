# OAuth contract

Claude on the web and phone, and other MCP clients that cannot hold a token, connect through the browser. The result is the same kind of connection as in [mcp.md](mcp.md): a name, rights, servers and an end, and the same rules at every call. `HUB` is `TEMUKU_PUBLIC_URL`. Without it, or when it is neither https nor a loopback address, every path here answers 404.

## Rules that must hold

1. Nobody but the person at the consent page decides rights and servers. What a client asks for is shown, never preselected. The page starts with `read`.
2. A code works once, for 60 seconds, for one client, one redirect address and one PKCE verifier.
3. A redirect goes only to an address that the client registered, compared as a whole string. Until client and address are checked, errors are shown on our page and never sent on.
4. A refresh token works once. When one comes back a second time, the connection ends, the history says so and a message goes out: one of the two holders stole it. Two requests at once count as that too: one gets tokens, then the connection ends. So does a client that lost the answer and tries again: the person connects again.
5. Codes and tokens are stored as hashes and never appear in a log, an error or a page.

## Paths

| Path | Answer |
|---|---|
| `GET /.well-known/oauth-protected-resource/mcp` and `.../oauth-protected-resource` | `{resource: "HUB/mcp", authorization_servers: ["HUB"], scopes_supported, bearer_methods_supported: ["header"], resource_name: "Temuku"}` |
| `GET /.well-known/oauth-authorization-server` | `issuer: "HUB"`, the endpoints below, `response_types_supported: ["code"]`, `grant_types_supported: ["authorization_code", "refresh_token"]`, `code_challenge_methods_supported: ["S256"]`, `token_endpoint_auth_methods_supported: ["none"]`, `authorization_response_iss_parameter_supported: true`, `scopes_supported: ["read", "logs", "deploy", "propose"]` |
| `POST /oauth/register` | Dynamic client registration, 201 |
| `GET /oauth/authorize` | The consent page of the web app |
| `POST /oauth/token` | Code or refresh token for new tokens |
| `POST /oauth/revoke` | Ends the connection of a token, with a line in the history and a message. Always 200, also for an unknown one |

A 401 of `/mcp` says `WWW-Authenticate: Bearer resource_metadata="HUB/.well-known/oauth-protected-resource/mcp", scope="read"`.

**Registration stores nothing.** The client id is `tmc_` and the base64url form of `{name, redirect_uris}`. A signature would add nothing, because anybody may register anything: the person at the consent page sees name and address and decides. A program is never refused for its name: the hub shows what is left of it under the rule for names of connections ([mcp.md](mcp.md)), at most 100 characters, with a space for everything else. `client_name` in the answer is that name. 1 to 5 redirect addresses of at most 500 characters, `https`, or `http` on `localhost`, `127.0.0.1` or `[::1]`, without fragment and user. The host is in small letters and plain ASCII, so that every browser reads the same one; an IPv4 address is written with four numbers. The id is checked in full whenever it comes back, because anybody can write one without registering. Refused with `invalid_redirect_uri` or `invalid_client_metadata`. Only public clients: another `token_endpoint_auth_method` than `none` is answered with `none`. Documents behind a URL as client id (CIMD) are not supported yet, because the hub would have to fetch addresses that strangers choose.

**Tokens.** The access token is `tma_`, lasts 1 hour and works only at `/mcp`. The refresh token is `tmf_`, lasts 30 days without use, and never longer than the connection. `resource`, when sent, must be `HUB/mcp`, at the consent and at the token endpoint. A refresh replaces both, so the access token before it stops at once. A connection whose refresh token ran out is over: it no longer counts, and its name is free.

Codes live in memory, at most 5 for each person: after a restart of the hub the person connects again. The first request that names a code uses it up, whatever else is wrong with it. One that names several uses up all of them. A code also dies with any change of the password of its person. At the exchange the rights are cut to what the person may still give.

Each kind of token opens one door: `tma_` only `/mcp`, `tmf_` only the token endpoint, `tmm_` never the token endpoint. Errors of the token endpoint have the form of RFC 6749 with `no-store`, at most 30 requests a minute for each client address that name no code and no refresh token the hub knows (429 with `Retry-After`). So junk stops nobody who shares the address. Nothing that a stranger sends writes to the database.

Browser pages of other sites are no clients: `OPTIONS` gets a plain 405, and no answer allows an origin.

## Consent

The web app shows `/oauth/authorize` after login, also with two-step login, and asks the hub. It sends the query as it came, without the `?`. Each of the three checks it from the start. Every error of the query is told on our page, with the code `invalid_request`, and nothing is sent on: not even errors that OAuth would let us send to a right address. A field that is there twice is an error, unknown fields and unknown scopes are ignored.

| Method and path | Body | Result |
|---|---|---|
| `POST /api/oauth/check` | `{query: string}` | `Consent`, or 400 with a sentence for the page |
| `POST /api/oauth/approve` | `{query, name, rights, servers: string[] \| null, days}` | `{redirect: string}` with `code`, `state`, `iss`. Errors as for `POST /api/connections` |
| `POST /api/oauth/deny` | `{query}` | `{redirect: string}` with `error=access_denied`, `state`, `iss` |

```ts
type Consent = { client: string; address: string; asks: Right[]; loopback: boolean }
  // client: chosen by the client, foreign text. address: the host the person goes back to
```

The browser goes to `redirect` itself. The connection is made when the code is exchanged, so a code nobody uses leaves nothing behind. `Connection` gets `kind: 'token' | 'oauth'`, and `client`, for the second kind name and address in one text such as `Claude (claude.ai)`: foreign text. It is null for the first kind.

## Web

One page without side bar: who asks (as foreign text, with the warning that anybody can choose this name), where the person goes back to, as which user they are logged in, the name of the connection, rights, servers and end as on the page AI agents, Deny and Allow. A line always says to go on only after starting this oneself: a stranger can start it in their own Claude account and send the link. For an address outside `claude.ai`, `claude.com` and this computer a line asks to check it. Allow is not the default focus. The page AI agents explains how to connect claude.ai: the address `HUB/mcp` under connectors.
