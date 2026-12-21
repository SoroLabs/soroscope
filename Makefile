.PHONY: core-fmt core-clippy core-test contracts-wasm32 web-lint web-build docker-up

core-fmt:
	cd core && cargo fmt --all -- --check

core-clippy:
	cd core && cargo clippy --all-targets -- -D warnings

core-test:
	cd core && cargo test

contracts-wasm32:
	rustup target add wasm32-unknown-unknown
	@for c in hello_soroban liquidity_pool emergency_guard cross-chain-payload twap_oracle; do \
		cargo build -p $$c --target wasm32-unknown-unknown --release --locked || exit 1; \
	done

web-lint:
	cd web && npm run lint

web-build:
	cd web && npm run build

docker-up:
	docker compose up --build