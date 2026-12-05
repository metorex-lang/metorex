# A Linux build of metorex, in the image CI runs on, so a failure that shows
# only on Linux can be reproduced without waiting for CI.
#
# The repository is mounted at /work when the container runs rather than
# copied in, so a build here reads the working tree as it stands.
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive

# Without a locale Ruby reads and writes text as US-ASCII, and the gem suites
# are written for UTF-8, as on a developer's machine.
ENV LANG=C.UTF-8

# `git` is what a gemspec lists its files through, and a suite that loads
# its gem through Bundler reads the gemspec. `binutils` carries the tools
# RbConfig names, such as the one that strips a binary. `libcrypt-dev`
# carries the library `String#crypt` links against, which Linux keeps
# separate from the C library. `mold` is the linker the Rust builds use,
# since linking dominates a rebuild. `netbase` carries /etc/services, which
# a port named by its service reads. `tzdata` and `tzdata-legacy` carry the
# zones a time in a named place is read against, down to the older names a
# spec still writes. `libyaml-dev` is what Ruby loads YAML through.
# `libffi-dev` is what ffi's extension calls C through, and `libxml2-dev`
# and `libxslt1-dev` are the libraries nokogiri's extension links against.
# activestorage's tests analyze and transform images, video, and PDFs with
# `imagemagick`, `libvips-tools`, `ffmpeg`, and `poppler-utils`, and skip the
# tests whose tool is missing. `zlib1g-dev` is the zlib an extconf.rb links
# against when it checks for a library.
RUN apt-get update \
  && apt-get install -y --no-install-recommends \
       binutils \
       build-essential \
       ca-certificates \
       curl \
       ffmpeg \
       git \
       imagemagick \
       libcrypt-dev \
       libffi-dev \
       libvips-tools \
       libxml2-dev \
       libxslt1-dev \
       libyaml-dev \
       mold \
       netbase \
       pkg-config \
       poppler-utils \
       procps \
       time \
       tzdata \
       tzdata-legacy \
       zlib1g-dev \
  && rm -rf /var/lib/apt/lists/*

# The mspec driver runs under Ruby, and the vendored suite is written for the
# release metorex reports itself as. Ubuntu carries no package for it, so the
# build the CI runner installs is unpacked here, which is the same Ruby by the
# same route rather than one built from source.
ARG RUBY_VERSION=4.0.10
ARG TARGETARCH
RUN case "$TARGETARCH" in \
      amd64) built_for=x64 ;; \
      arm64) built_for=arm64 ;; \
      *) echo "no prebuilt Ruby for $TARGETARCH" >&2; exit 1 ;; \
    esac \
  && mkdir -p "/opt/hostedtoolcache/Ruby/$RUBY_VERSION" \
  && curl -fsSL \
       "https://github.com/ruby/ruby-builder/releases/download/ruby-$RUBY_VERSION/ruby-$RUBY_VERSION-ubuntu-24.04-$built_for.tar.gz" \
    | tar xz -C "/opt/hostedtoolcache/Ruby/$RUBY_VERSION" \
  && ln -s "/opt/hostedtoolcache/Ruby/$RUBY_VERSION/$built_for" /usr/local/ruby

# The build is made for the place the runner keeps it, which is where it is
# unpacked, so what it holds is found without being told where to look.
ENV PATH=/usr/local/ruby/bin:$PATH

# The container runs as an account of its own rather than as root, since a
# test that asks what a file refuses passes for root whatever the file says.
# The account is given the ids the host builds under, so what it writes to the
# mounted tree belongs to whoever started it, and it is a real account in the
# password database, which `Etc.getpwuid` and `File.expand_path "~"` read.
ARG UID=1000
ARG GID=1000
# The base image already has an `ubuntu` account with id 1000, the id a Linux
# host's first user and the Jenkins pods build under, so whatever account
# holds the id is removed first.
RUN if existing=$(getent passwd "$UID"); then userdel --remove "${existing%%:*}"; fi \
  && if ! getent group "$GID" >/dev/null; then groupadd --gid "$GID" builder; fi \
  && useradd --uid "$UID" --gid "$GID" --create-home --shell /bin/bash builder

ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH

# The toolchain is installed by that account, so it can build with it and
# the volume mounted over the registry takes the same ownership. Changing
# ownership after a root install rewrites every file of the toolchain, which
# under rootless BuildKit takes longer than the stage allows. The build
# directory and the directory the spec suite compiles C extensions into
# belong to it too, so the volume mounted over each can be written to.
RUN mkdir -p "$RUSTUP_HOME" "$CARGO_HOME/registry" /work/target /work/ruby/spec/ext \
  && chown "$UID:$GID" "$RUSTUP_HOME" "$CARGO_HOME" "$CARGO_HOME/registry" \
       /work /work/target /work/ruby /work/ruby/spec /work/ruby/spec/ext

USER builder

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
  | sh -s -- -y --default-toolchain stable --profile minimal \
       --component rustfmt --component clippy --component llvm-tools-preview

# Coverage compiles the tests its own way, so the tool CI measures with is
# part of the image rather than something to install when a run needs it.
# cargo-llvm-cov drives the llvm-tools component added above.
RUN cargo install cargo-llvm-cov --locked

# CI runs the Rust tests with cargo-nextest, which prints a failing test's
# output after the run rather than among the others and writes a JUnit
# report for Jenkins.
RUN cargo install cargo-nextest --locked

WORKDIR /work
CMD ["cargo", "test"]
