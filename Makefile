.PHONY: build release test check clean install

build:
	cargo build

release:
	cargo build --release

test:
	cargo test

check:
	cargo check

clean:
	cargo clean

install:
	cargo install --path .
