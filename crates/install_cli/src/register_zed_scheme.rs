use gpui::{AsyncApp, actions};

actions!(
    cli,
    [
        /// Registers the QMR Zed URL scheme for this release channel.
        #[action(deprecated_aliases = ["cli::RegisterZedScheme"])]
        RegisterQmrZedScheme
    ]
);

pub async fn register_zed_scheme(cx: &AsyncApp) -> anyhow::Result<()> {
    cx.update(|cx| {
        let channel = release_channel::ReleaseChannel::global(cx);
        cx.register_url_scheme(channel.url_scheme())
    })
    .await
}
