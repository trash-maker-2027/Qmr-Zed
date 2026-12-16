# QMR Zed CLI

## Testing

You can test your changes to the `cli` crate by first building the main QMR Zed binary:

```
cargo build -p zed
```

And then building and running the `cli` crate with the following parameters:

```
cargo run -p cli -- --editor ./target/debug/qmrzed.exe
```
