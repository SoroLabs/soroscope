# Troubleshooting

Common local setup failures and how to fix them.

## Rust toolchain / rustup

**`cargo: command not found` or `rustup: command not found`**

Install rustup, then restart your shell:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

**Wrong toolchain version / build errors after an update**

```bash
rustup show
rustup update
rustup toolchain install stable
rustup default stable
```

**macOS:** if `cargo` is still missing, ensure `~/.cargo/bin` is on your `PATH` in `~/.zshrc` (or `~/.bash_profile`).

**Windows:** install the [Visual Studio C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) — the MSVC linker is required. Use the `x86_64-pc-windows-msvc` toolchain.

**Linux:** install a C linker and OpenSSL headers:

```bash
sudo apt-get install -y build-essential pkg-config libssl-dev
```

## Missing `wasm32-unknown-unknown` target

**`error[E0463]: can't find crate for 'core'` / `target may not be installed`**

```bash
rustup target add wasm32-unknown-unknown
rustup target list --installed
```

If the target was installed with a different toolchain, re-run the command after `rustup default stable`.

## Node.js version mismatch

**`Unsupported engine` / `SyntaxError` / install failures**

Use Node 18+ (LTS recommended). Check and switch versions:

```bash
node --version
nvm install 20
nvm use 20
```

**Windows:** use [nvm-windows](https://github.com/coreybutler/nvm-windows) or install Node from [nodejs.org](https://nodejs.org/).

After switching versions, reinstall dependencies:

```bash
rm -rf node_modules package-lock.json
npm install
```

## Soroban RPC / CORS problems

**`Failed to fetch` / CORS errors in the browser**

- Confirm the RPC URL is correct and reachable:

```bash
curl -X POST "$SOROBAN_RPC_URL" \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"getHealth"}'
```

- Ensure the RPC endpoint allows your origin. Local RPC (`http://localhost:8000`) must be started with CORS enabled; when running the local network via Docker, expose the RPC port (`8000`) and set `SOROBAN_RPC_URL` accordingly.
- Avoid mixing `http://` and `https://` between the app and the RPC endpoint — browsers block mixed content.
- If using a proxy, forward the `Origin` header and return `Access-Control-Allow-Origin`.

**`Connection refused` on local RPC**

Start the local network and wait for it to be healthy before running the app:

```bash
docker compose up -d
docker compose logs -f stellar
```

## Docker build / run issues

**`Cannot connect to the Docker daemon`**

Start Docker Desktop (macOS/Windows) or the daemon (Linux):

```bash
sudo systemctl start docker
```

**Permission denied on Linux**

Add your user to the `docker` group, then log out and back in:

```bash
sudo usermod -aG docker "$USER"
```

**Build fails with stale cache or missing files**

```bash
docker compose down -v
docker system prune -f
docker compose build --no-cache
docker compose up -d
```

**Port already in use**

Find and stop the conflicting process, or change the mapped port in `docker-compose.yml`:

```bash
# macOS/Linux
lsof -i :8000
# Windows
netstat -ano | findstr :8000
```

**Windows:** ensure Docker Desktop is using WSL 2 backend and that the project is cloned inside the WSL filesystem for best performance.

## Still stuck?

Open an issue with your OS, tool versions (`rustc --version`, `node --version`, `docker --version`), and the full error output.