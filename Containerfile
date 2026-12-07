FROM cgr.dev/chainguard/wolfi-base AS gh
RUN apk add --no-cache gh

FROM docker.io/library/rust:1.100-slim

ARG SEVENZ_VERSION=26.06
ARG SEVENZ_SHA256=2b539cf067b2ad48e1baa5093dbaa8818b73542d1222a0ffde9dc5f2922ea62e

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl xz-utils git python3 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=gh /usr/bin/gh /usr/local/bin/gh

# Official 7-Zip engine (7zz), verified against the release digest
RUN set -eu; \
    asset="7z$(echo ${SEVENZ_VERSION} | tr -d .)-linux-x64.tar.xz"; \
    curl -fsSL -o /tmp/7z.tar.xz \
      "https://github.com/ip7z/7zip/releases/download/${SEVENZ_VERSION}/${asset}"; \
    echo "${SEVENZ_SHA256}  /tmp/7z.tar.xz" | sha256sum -c -; \
    mkdir -p /usr/local/lib/7zip; \
    tar -xJf /tmp/7z.tar.xz -C /usr/local/lib/7zip; \
    ln -s /usr/local/lib/7zip/7zz /usr/local/bin/7zz; \
    rm -f /tmp/7z.tar.xz

# Repo-agnostic git identity and credential plumbing for in-container bump runs
RUN printf '[user]\n\tname = 7zfm-rust-bump-bot\n\temail = actions@users.noreply.github.com\n[credential]\n\thelper = !gh auth git-credential\n' > /etc/gitconfig

COPY rust-toolchain.toml /workspace/rust-toolchain.toml
WORKDIR /workspace
RUN rustup toolchain install && rustup component add clippy rustfmt
