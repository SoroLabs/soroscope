.PHONY: core-fmt core-clippy core-test web-lint web-build docker-up

core-fmt:
	cd core && cargo fmt --all -- --check

core-clippy:
	cd core && cargo clippy --all-targets -- -D warnings

core-test:
	cd core && cargo test

web-lint:
	cd web && npm run lint

web-build:
	cd web && npm run build

docker-up:
	docker compose up --build