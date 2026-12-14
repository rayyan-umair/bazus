# Setting up an office

*Rayyan*

For a handful to a few dozen PCs. You need one machine that is usually on, and a few minutes.

## The easy way: the setup window

On the PC that will run the office, install Bazus and, in the setup window, choose **This PC runs the office**.
It asks for the names other PCs will use for it, a port, and your sign-in name and password, then creates
everything below for you. Settings → **Run setup again** gets you back there later.

When it is done, type each PC's name and choose **Save a join file**. On that PC, install Bazus and choose
**This PC reports to an office** in its setup window, or **Join an office** in Settings, and pick the file.
Bazus tries the connection first and deletes the file once it has worked.

The office then runs inside Bazus on that PC, for as long as Bazus runs there. Windows will ask once whether
Bazus may use the network: allow private networks only. The rest of this page is the same thing done by hand,
for a server without a screen.

## 1. Prepare the server

Build the page and the command on any machine with Rust and Node.js:

```
cargo build --release -p bazus-cli
npm ci --prefix apps/interface
npm run --prefix apps/interface build:office
```

Copy `target/release/bazus` (`bazus.exe` on Windows) and the folder `apps/interface/dist/office` to the
server, and rename that folder to `office-pages`. Then, on the server:

```
bazus office init bazus.local 192.168.1.20
bazus office add-person dana
bazus office serve
```

Give `init` every name or address the PCs will use. It creates a certificate authority that exists only for
this office, signs one certificate, and throws the authority's key away.

Open port 8443 in the server's firewall, for the local network only. **Do not put it on the internet.** For
people outside the office, use the VPN you already have.

## 2. Add the PCs

```
bazus office add-pc Reception --server https://bazus.local:8443
```

This writes `Reception.bazusjoin`. Carry it to that PC, and run there:

```
bazus join Reception.bazusjoin
```

Restart Bazus on the PC and **delete the join file**. It contains that PC's secret. (The setup window and
Settings do both for you.)

## 3. Look

Open `https://bazus.local:8443`. The browser does not know your authority yet, so it will warn you. Either
install `office-data/authority.pem` as a trusted authority on the PCs that will look, or check that the
certificate in the warning is the one in `office-data/server.pem`.

## Everyday things

| | |
| --- | --- |
| New password | `bazus office add-person dana`, again |
| Somebody left | `bazus office remove-person dana`, then restart the server |
| Lost or stolen PC | `bazus office remove-pc Reception` |
| Who signed in? | `bazus office audit` |
| Backup | The folder `office-data`. Keep the copy as private as the original |

## What protects it

- Every request needs a session or a PC's token, except the sign-in page itself.
- Passwords are stored with Argon2. Tokens are stored as fingerprints only.
- Five wrong passwords from one address mean a five-minute pause.
- PCs accept exactly one certificate authority: yours.
- The page can look and nothing else. People and PCs are managed on the server itself: in Bazus's Settings there, or at its command line.

On Windows, `office-data` inherits the permissions of the folder you create it in. Put it where only
administrators can read, because `server.key` is in there.
