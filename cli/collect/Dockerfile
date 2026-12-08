# qloudpulse-collect on distroless: a release's static Linux binary, run as nonroot (65532), and nothing else. The
# context holds amd64/qloudpulse-collect and arm64/qloudpulse-collect, from the release's archives. The release
# workflow builds the published image this way; cli/collect/README.md, "In Kubernetes", shows how to build your own.
FROM gcr.io/distroless/static-debian13:nonroot@sha256:8ce6dd87e9823c5b48dcfb2c8604714ccb351ce59607327bcc4957448da279b5
ARG TARGETARCH
COPY ${TARGETARCH}/qloudpulse-collect /usr/local/bin/qloudpulse-collect
ENV QLOUDPULSE_COLLECT_CONFIG=/etc/qloudpulse/qloudpulse-collect.toml QLOUDPULSE_NO_UPDATE_CHECK=1
ENTRYPOINT ["/usr/local/bin/qloudpulse-collect"]
CMD ["run", "--ui"]
