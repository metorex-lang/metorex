#!/usr/bin/env bash
# Runs the test suites of the gems under gems/ against Metorex, each test
# file in a process of its own and in a copy of its gem of its own, and
# prints the totals.
#
#   scripts/run_gem_suites.sh [GEM...]
#
# GEM is a name the table below lists, the gem's directory under gems/. With none named, every suite runs.
# Each gem is a submodule at the release tag of the version Ruby 4.0.10
# ships, and its suite runs against its own library, which goes on the load
# path ahead of the one Metorex carries.
#
# ENGINE=mri runs each file under MRI in place of Metorex. With RECORD=1 the
# counts each file reached are stored as that engine's in
# scripts/gem_suite_results.tsv. A Metorex run then lists the files whose
# counts differ from MRI's there. With CHECK=1 a Metorex run is compared with
# the Metorex counts stored there instead, and fails when a file passes fewer
# examples than it did. With LOG_DIR set, what each file printed is copied
# there, named after the file. FILE_TIMEOUT is the longest one file may run,
# 300 seconds unless set, and SANDBOX_FILE_TIMEOUT the longest one of
# simplecov's sandbox spec files, RuboCop's command line spec files or
# railties' test files may, 900 unless set, and STRESS_FILE_TIMEOUT the
# longest thread_safe's torture spec or railties' configuration and test
# runner tests may, 1800 unless set. FILES, a space-separated list of test
# files as the table's patterns name them, runs only those.
#
# A gem with a directory under scripts/gem_suite/bundles runs with
# BUNDLE_GEMFILE naming the Gemfile there, whose gems
# scripts/install_gem_suite_gems.sh installs under GEM_BUNDLES.

set -euo pipefail
shopt -s globstar

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}"
# METOREX names another binary, such as a release build.
METOREX="${METOREX:-$TARGET_DIR/debug/metorex}"
# On a Mac, one job per performance core, since a file on an efficiency core
# runs slower and can pass a spec's own time limit.
JOBS="${JOBS:-$(sysctl -n hw.perflevel0.physicalcpu 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4)}"
# The longest one test file may run before its process is stopped.
FILE_TIMEOUT="${FILE_TIMEOUT:-300}"
ENGINE="${ENGINE:-metorex}"
# The MRI the checkout names, by the path of its own binary, since each file
# runs in a directory outside the checkout, where a version manager such as
# rbenv would choose another.
MRI="${MRI:-$(cd "$REPO_ROOT" && ruby -e "print RbConfig.ruby")}"
# A test that starts `ruby` itself reaches the same one.
if [ "$ENGINE" = "mri" ]; then
  export PATH="$(dirname "$MRI"):$PATH"
fi
case "$ENGINE" in
  metorex | mri) ;;
  *) echo "run_gem_suites.sh: ENGINE is metorex or mri" >&2; exit 2 ;;
esac
export SUITE_RESULTS="$REPO_ROOT/scripts/gem_suite_results.tsv"
BUNDLES="$REPO_ROOT/scripts/gem_suite/bundles"
# shellcheck source=gem_suite/bundle_paths.sh
. "$REPO_ROOT/scripts/gem_suite/bundle_paths.sh"

if [ ! -f "$METOREX" ]; then
  echo "Building metorex..."
  cargo build --manifest-path "$REPO_ROOT/Cargo.toml"
fi

# Each gem's test files, as globs under its directory, and the arguments
# each file runs with: its library and test helpers on the load path, and
# what its own runner requires ahead of the files. A fourth field names a
# script run in the copy of the gem before the file, which writes what the
# gem's own build would generate. HELPERS holds the
# assertions Ruby's own repository keeps in tool/lib, which
# scripts/vendor_gems.rb copies in.
HELPERS="$REPO_ROOT/scripts/gem_suite/lib"
# The rspec command, for the suites written as RSpec specs.
RSPEC="$REPO_ROOT/scripts/gem_suite/rspec.rb"
# The minitest command, for the suites run with it.
MINITEST="$REPO_ROOT/scripts/gem_suite/minitest.rb"
SUITES=(
  "minitest|test/minitest/test_*.rb|-I lib -I test"
  "test-unit|test/test-*.rb test/*/test-*.rb|-I lib -I test -r test/unit"
  "power_assert|test/*_test.rb|-w -I lib -I test -r ./test/test_helper.rb"
  "rake|test/test_*.rb|-I lib -I test"
  "rexml|test/test_*.rb test/*/test_*.rb test/*/*/test_*.rb|-I lib -I test -I $HELPERS -r helper"
  "rss|test/test-*.rb|-I lib -I test -r test-unit -r rss-testcase"
  "net-imap|test/net/imap/test_*.rb|-I lib -I test/lib -I $HELPERS -r helper"
  "net-pop|test/net/pop/test_*.rb|-I lib -I test/lib -r helper"
  "net-smtp|test/net/smtp/test_*.rb|-I lib -I test"
  "base64|test/base64/test_*.rb|-I lib -I test"
  "json|test/json/*_test.rb|-I lib -I $HELPERS"
  "bigdecimal|test/bigdecimal/test_*.rb|-w -I lib -I test/lib -I $HELPERS -r helper"
  "rack|test/spec_*.rb|-I lib -I test -r bundler/setup"
  "rack-test|spec/rack/*_spec.rb spec/rack/test/*_spec.rb|-I lib -I spec -r bundler/setup"
  "sinatra/rack-protection|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "faraday|spec/faraday_spec.rb spec/faraday/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "faraday-net_http|spec/**/*_spec.rb|-I lib -I spec -I $REPO_ROOT/gems/faraday/spec/external_adapters -r bundler/setup $RSPEC"
  "multipart-post|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "excon|test/*_test.rb|-I lib -I test -r bundler/setup"
  "httpclient|test/test_*.rb|-I lib -I test -r bundler/setup"
  "http-cookie|test/test_*.rb|-I lib -I test -r bundler/setup"
  "domain_name|test/test_*.rb|-I lib -I test"
  "connection_pool|test/test_*.rb|-I lib -I test"
  "websocket-extensions|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "websocket-driver|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup -r websocket_mask $RSPEC"
  "msgpack|spec/*_spec.rb spec/cruby/*_spec.rb|-I lib -I spec -r bundler/setup -r msgpack/msgpack $RSPEC"
  "unf_ext|test/test_*.rb|-I lib -I test -r unf_ext.so"
  "unf|test/test_*.rb|-I lib -I test"
  "rb-fsevent|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "nio4r|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup -r nio4r_ext $RSPEC"
  "puma|test/test_*.rb|-I lib -I test -r bundler/setup"
  "ffi|spec/ffi/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "nokogiri|test/test_*.rb test/*/test_*.rb test/*/*/test_*.rb|-I lib -I test -r bundler/setup"
  "crass|test/test_*.rb|-w --enable-frozen-string-literal -I lib -I test -r bundler/setup"
  "loofah|test/**/test_*.rb|-I lib -I test -I $REPO_ROOT/gems/crass/lib -I $REPO_ROOT/gems/nokogiri/lib -r bundler/setup"
  "i18n|test/**/*_test.rb|-w -I lib -I test -r bundler/setup"
  "tzinfo|test/ts_all_ruby_format1.rb test/ts_all_ruby_format2.rb test/ts_all_zoneinfo.rb|-w -I lib -r bundler/setup"
  "multi_json|test/**/*_test.rb|-I lib -I test"
  "multi_xml|test/**/*_test.rb|-I lib -I test -r bundler/setup"
  "builder|test/test*.rb|-I lib -I . -I test -r bundler/setup"
  "mime-types|test/test_*.rb|-w -I lib -I test -I . -r bundler/setup -r minitest/autorun"
  "mini_mime|test/**/*_test.rb|-I lib -I test -r bundler/setup"
  "mail|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "addressable|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "public_suffix|test/**/*_test.rb|-I lib -I test -r bundler/setup"
  "jwt|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "dotenv|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "dotenv|test/**/*_test.rb|-I lib -I test -r bundler/setup"
  "netrc|test/test_*.rb|-I lib -I test"
  "rubyzip|test/**/*_test.rb|-I lib -I test -r bundler/setup"
  "thor|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "rainbow|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "ruby-progressbar|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "unicode-display_width|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "parallel|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "method_source|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "coderay|test/functional/suite.rb test/unit/suite.rb|-I lib -r bundler/setup"
  "coderay|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "pry|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "simplecov|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "docile|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "mini_portile2|test/test_*.rb|-I lib -I test -r bundler/setup"
  "ast|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "parser|test/**/test_*.rb|-w -I lib -I test -r bundler/setup|$REPO_ROOT/scripts/gem_suite/released_generated_files.rb"
  "regexp_parser|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC|$REPO_ROOT/scripts/gem_suite/released_generated_files.rb"
  "rubocop-ast|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC|$REPO_ROOT/scripts/gem_suite/released_generated_files.rb"
  "rubocop|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "erubi|test/test.rb|-w -I lib -I test -r bundler/setup"
  "tilt|test/*_test.rb|-w -I lib -I test -r bundler/setup"
  "zeitwerk|test/lib/**/test_*.rb|-I lib -I test -r bundler/setup $MINITEST"
  "sprockets|test/test_*.rb|-w -I lib -I test -r bundler/setup"
  "concurrent-ruby|spec/**/*_spec.rb|-I lib/concurrent-ruby -I lib/concurrent-ruby-edge -I spec -r bundler/setup $RSPEC"
  "thread_safe|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "aws-sdk-ruby/gems/aws-sdk-core|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC|$REPO_ROOT/scripts/gem_suite/aws_sdk_ruby_siblings.rb"
  "aws-sdk-ruby/gems/aws-sigv4|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC|$REPO_ROOT/scripts/gem_suite/aws_sdk_ruby_siblings.rb"
  "aws-sdk-ruby/gems/aws-partitions|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC|$REPO_ROOT/scripts/gem_suite/aws_sdk_ruby_siblings.rb"
  "aws-sdk-ruby/gems/aws-eventstream|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC|$REPO_ROOT/scripts/gem_suite/aws_sdk_ruby_siblings.rb"
  "aws-sdk-ruby/gems/aws-sdk-s3|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC|$REPO_ROOT/scripts/gem_suite/aws_sdk_ruby_siblings.rb"
  "aws-sdk-ruby/gems/aws-sdk-kms|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC|$REPO_ROOT/scripts/gem_suite/aws_sdk_ruby_siblings.rb"
  "jmespath|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "googleauth|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "googleauth|test/**/*_test.rb|-I lib -I test -r bundler/setup"
  "signet|spec/**/*_spec.rb|-I lib -I spec -r bundler/setup $RSPEC"
  "rails/activesupport|test/**/*_test.rb|-w -I lib -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -I test -I ../railties/lib -r bundler/setup|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "rails/activemodel|test/cases/**/*_test.rb|-w -I lib -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -I test -I ../railties/lib -r bundler/setup|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "rails/activerecord|test/cases/*_test.rb test/cases/assertions/**/*_test.rb test/cases/associations/**/*_test.rb test/cases/attribute_methods/**/*_test.rb test/cases/coders/**/*_test.rb test/cases/connection_adapters/**/*_test.rb test/cases/database_configurations/**/*_test.rb test/cases/fixture_set/**/*_test.rb test/cases/migration/**/*_test.rb test/cases/persistence/**/*_test.rb test/cases/relation/**/*_test.rb test/cases/scoping/**/*_test.rb test/cases/tasks/**/*_test.rb test/cases/type/**/*_test.rb test/cases/type_caster/**/*_test.rb test/cases/validations/**/*_test.rb test/cases/encryption/*_test.rb test/cases/encryption/cipher/*_test.rb test/cases/adapters/sqlite3/**/*_test.rb|-w -I lib -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -I test -I ../railties/lib -r $REPO_ROOT/scripts/gem_suite/activerecord_on_sqlite3.rb -r bundler/setup|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "rails/activerecord|test/cases/arel/**/*_test.rb|-w -I lib -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -I test -r bundler/setup -r active_model|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "rails/actionpack|test/**/*_test.rb|-w -I lib -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -I test -I ../railties/lib -r bundler/setup|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "rails/actionview|test/*_test.rb test/actionpack/**/*_test.rb test/activerecord/*_test.rb test/template/**/*_test.rb|-w -I lib -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -r $REPO_ROOT/scripts/gem_suite/one_parallel_worker.rb -I test -I ../railties/lib -r bundler/setup|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "rails/actionmailer|test/*_test.rb|-w -I lib -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -I test -I ../railties/lib -r bundler/setup|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "rails/activejob|test/cases/adapter_test.rb test/cases/argument_serialization_test.rb test/cases/callbacks_test.rb test/cases/continuation_test.rb test/cases/enqueue_after_transaction_commit_test.rb test/cases/exceptions_test.rb test/cases/instrumentation_test.rb test/cases/job_serialization_test.rb test/cases/logging_test.rb test/cases/queue_adapter_test.rb test/cases/queue_naming_test.rb test/cases/queue_priority_test.rb test/cases/queuing_test.rb test/cases/rescue_test.rb test/cases/serializers_test.rb test/cases/structured_event_subscriber_test.rb test/cases/test_case_test.rb test/cases/test_helper_test.rb test/cases/timezones_test.rb test/cases/translation_test.rb|-w -I lib -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -I test -I ../railties/lib -r bundler/setup|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "globalid|test/cases/*_test.rb|-w -I lib -I test -r cgi/escape -r bundler/setup -r helper"
  "rails/actioncable|test/channel/base_test.rb test/channel/broadcasting_test.rb test/channel/naming_test.rb test/channel/periodic_timers_test.rb test/channel/rejection_test.rb test/channel/stream_test.rb test/channel/test_case_test.rb test/client_test.rb test/connection/authorization_test.rb test/connection/base_test.rb test/connection/callbacks_test.rb test/connection/client_socket_test.rb test/connection/cross_site_forgery_test.rb test/connection/identifier_test.rb test/connection/multiple_identifiers_test.rb test/connection/stream_test.rb test/connection/string_identifier_test.rb test/connection/subscriptions_test.rb test/connection/test_case_test.rb test/server/base_test.rb test/server/broadcasting_test.rb test/server/health_check_test.rb test/subscription_adapter/async_test.rb test/subscription_adapter/base_test.rb test/subscription_adapter/inline_test.rb test/subscription_adapter/redis_test.rb test/subscription_adapter/subscriber_map_test.rb test/subscription_adapter/test_adapter_test.rb test/test_helper_test.rb test/worker_test.rb|-w -I lib -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -I test -I ../railties/lib -r bundler/setup|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "rails/activestorage|test/analyzer/audio_analyzer_test.rb test/analyzer/image_analyzer/image_magick_test.rb test/analyzer/image_analyzer/vips_test.rb test/analyzer/video_analyzer_test.rb test/controllers/blobs/proxy_controller_test.rb test/controllers/blobs/redirect_controller_test.rb test/controllers/direct_uploads_controller_test.rb test/controllers/disk_controller_test.rb test/controllers/representations/proxy_controller_test.rb test/controllers/representations/redirect_controller_test.rb test/engine_test.rb test/fixture_set_test.rb test/image_magick_test.rb test/jobs/analyze_job_test.rb test/jobs/preview_image_job_test.rb test/jobs/purge_job_test.rb test/jobs/transform_job_test.rb test/migrations_test.rb test/models/attached/many_test.rb test/models/attached/one_test.rb test/models/attachment_test.rb test/models/blob_test.rb test/models/filename_test.rb test/models/presence_validation_test.rb test/models/preview_test.rb test/models/reflection_test.rb test/models/representation_test.rb test/models/strict_loading_test.rb test/models/variant_test.rb test/models/variant_with_record_test.rb test/previewer/mupdf_previewer_test.rb test/previewer/poppler_pdf_previewer_test.rb test/previewer/video_previewer_test.rb test/service/configurator_test.rb test/service/disk_public_service_test.rb test/service/disk_service_test.rb test/service/gcs_public_service_test.rb test/service/gcs_service_test.rb test/service/mirror_service_test.rb test/service/registry_test.rb test/service/s3_public_service_test.rb test/service/s3_service_test.rb test/service_test.rb test/structured_event_subscriber_test.rb test/template/audio_tag_test.rb test/template/image_tag_test.rb test/template/video_tag_test.rb test/urls/rails_storage_proxy_url_test.rb test/urls/rails_storage_redirect_url_test.rb|-w -I lib -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -I app/controllers -I test -I ../railties/lib -r bundler/setup|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "rails/railties|test/**/*_test.rb|-w -I lib -I test -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -r $REPO_ROOT/scripts/gem_suite/gem_path_from_bundle.rb -r bundler/setup -r isolation/abstract_unit|$REPO_ROOT/scripts/gem_suite/rails_siblings.rb"
  "shoulda-matchers|spec/unit/**/*_spec.rb spec/acceptance/**/*_spec.rb|-w -I lib -I spec -r bundler/setup -r ./spec/report_warnings $RSPEC"
  "sprockets-rails|test/test_*.rb|-w -I lib -I test -r $REPO_ROOT/scripts/gem_suite/one_test_at_a_time.rb -r bundler/setup"
  "rails-dom-testing|test/*_test.rb|-w -I lib -I test -r bundler/setup"
  "rails-html-sanitizer|test/*_test.rb|-w -I lib -I test -r bundler/setup"
  "redis|test/redis/*_test.rb test/distributed/*_test.rb test/modules/*_test.rb|-I lib -I test -r bundler/setup"
  "racc|test/test_*.rb|--enable-frozen-string-literal -I lib -I test/lib -I $HELPERS -r helper|$REPO_ROOT/scripts/gem_suite/racc_parser_text.rb"
)

# The C extensions of each gem, by the extconf.rb that builds each, and the
# arguments it takes. Before the gem's files run, each is built under the
# engine they run with, outside the checkout, and installed into a directory
# each file has on its load path. nokogiri's links the libxml2 and libxslt
# the system provides and compiles the gumbo parser from the checkout, where
# its own build would download and compile both libraries. loofah's tests
# load nokogiri's.
EXTENSIONS=(
  "websocket-driver|ext/websocket-driver/extconf.rb"
  "msgpack|ext/msgpack/extconf.rb"
  "unf_ext|ext/unf_ext/extconf.rb"
  "nio4r|ext/nio4r/extconf.rb"
  "puma|ext/puma_http11/extconf.rb"
  "ffi|ext/ffi_c/extconf.rb"
  "nokogiri|ext/nokogiri/extconf.rb|--use-system-libraries --gumbo-dev"
  "loofah|../nokogiri/ext/nokogiri/extconf.rb|--use-system-libraries --gumbo-dev"
)

# The gems whose test files run one after another, since each of them
# starts a server on the same fixed port, or, for redis, empties the
# databases of the one server every file shares, or, for shoulda-matchers,
# generates its Rails application in the same directory under /tmp.
ONE_AT_A_TIME=(excon mini_portile2 redis shoulda-matchers)

# The gems whose test helpers refuse to run unless the Gemfile is in the
# checkout's gemfiles directory, where Appraisal writes one for each
# version of Rails. Their Gemfile is copied there. The list is a string,
# since the processes xargs starts are not passed arrays.
APPRAISED="shoulda-matchers"

# The test files that run by themselves once every other file has finished,
# since a test in them gives a process it starts a fixed time to answer, and
# that time runs out while other files keep the machine busy: railties'
# console tests wait 30 seconds for a console's first prompt.
RUN_ALONE=(rails/railties/test/application/console_test.rb)

# The longest one of simplecov's sandbox spec files may run, each of which
# boots a Rails application and runs its tests once per example, one of
# RuboCop's command line spec files, each of which runs RuboCop over a
# project once per example, or one of railties' test files, each of which
# generates and boots Rails applications.
SANDBOX_FILE_TIMEOUT="${SANDBOX_FILE_TIMEOUT:-900}"
# The longest thread_safe's torture spec may run, which takes a cache through
# millions of operations from 40 threads and runs for about 40 seconds under
# MRI and 15 minutes under Metorex, or railties' configuration and test
# runner tests, which boot an application for each of their tests one after
# another and run for two to three minutes under MRI.
STRESS_FILE_TIMEOUT="${STRESS_FILE_TIMEOUT:-1800}"
one_at_a_time() {
  local held
  for held in "${ONE_AT_A_TIME[@]}"; do
    [ "$held" = "$1" ] && return 0
  done
  return 1
}
appraised() {
  local held
  for held in $APPRAISED; do
    [ "$held" = "$1" ] && return 0
  done
  return 1
}
runs_alone() {
  local held
  for held in "${RUN_ALONE[@]}"; do
    [ "$held" = "$1" ] && return 0
  done
  return 1
}

WANTED=("$@")
for named in ${WANTED[@]+"${WANTED[@]}"}; do
  listed=""
  for row in "${SUITES[@]}"; do
    [ "${row%%|*}" = "$named" ] && listed=1
  done
  if [ -z "$listed" ]; then
    echo "run_gem_suites.sh: no suite is listed for $named" >&2
    exit 2
  fi
done
wanted() {
  [ ${#WANTED[@]} -eq 0 ] && return 0
  local held
  for held in "${WANTED[@]}"; do
    [ "$held" = "$1" ] && return 0
  done
  return 1
}

WORK_DIR=$(mktemp -d -t metorex_gem_suites.XXXXXX)
REDIS_PID=""
trap '[ -n "$REDIS_PID" ] && kill "$REDIS_PID" 2> /dev/null && wait "$REDIS_PID"; rm -rf "$WORK_DIR"' EXIT
# redis's suite connects to a server on port 6381 and through the unix
# socket REDIS_SOCKET_PATH names. With REDIS_SOCKET_PATH set, a server
# started elsewhere is used, as Jenkins starts one beside the build.
if wanted redis && [ -z "${REDIS_SOCKET_PATH:-}" ]; then
  export REDIS_SOCKET_PATH="$WORK_DIR/redis.sock"
  redis-server "$REPO_ROOT/gems/redis/test/support/redis.conf" --port 6381 \
    --unixsocket "$REDIS_SOCKET_PATH" --unixsocketperm 700 --dir "$WORK_DIR" \
    --logfile "$WORK_DIR/redis.log" &
  REDIS_PID=$!
  for _ in $(seq 50); do
    redis-cli -s "$REDIS_SOCKET_PATH" ping > /dev/null 2>&1 && break
    sleep 0.1
  done
  if ! redis-cli -s "$REDIS_SOCKET_PATH" ping > /dev/null 2>&1; then
    echo "run_gem_suites.sh: redis-server did not start, see $WORK_DIR/redis.log" >&2
    exit 2
  fi
fi
# A test that starts `ruby` by name, as thor's do, starts Metorex in a
# Metorex run, through a link named `ruby` ahead of the others on PATH. It
# names the link `metorex` beside it, which is how thor tells that `ruby` in
# Metorex's bin directory runs Metorex.
if [ "$ENGINE" = "metorex" ]; then
  mkdir -p "$WORK_DIR/bin"
  ln -s "$(cd "$(dirname "$METOREX")" && pwd -P)/$(basename "$METOREX")" "$WORK_DIR/bin/metorex"
  ln -s metorex "$WORK_DIR/bin/ruby"
  # A test that runs `bundle`, as simplecov's sandboxes do, runs the
  # Bundler Metorex carries, as `bundle` runs MRI's in an MRI run. A first
  # argument of `_VERSION_`, as shoulda-matchers' acceptance specs pass,
  # names the Bundler version to run, as in the `bundle` RubyGems writes.
  cat > "$WORK_DIR/bin/bundle" <<'BUNDLE'
#!/bin/sh
case "$1" in
  _*_)
    version="${1#_}"
    export BUNDLER_VERSION="${version%_}"
    shift
    ;;
esac
exec "$(dirname "$0")/ruby" -e 'require "bundler"; require "bundler/friendly_errors"; Bundler.with_friendly_errors { require "bundler/cli"; Bundler::CLI.start(ARGV, debug: true) }' -- "$@"
BUNDLE
  chmod +x "$WORK_DIR/bin/bundle"
  export PATH="$WORK_DIR/bin:$PATH"
fi
# An extension built under Metorex links the OpenSSL that MRI was configured
# with, as one built under MRI does. Otherwise mkmf takes whichever one
# pkg-config finds first.
EXTCONF_ARGS=()
if [ "$ENGINE" = "mri" ]; then
  ENGINE_COMMAND="$MRI"
else
  ENGINE_COMMAND="$METOREX"
  openssl_dir="$("$MRI" -e 'print RbConfig::CONFIG["configure_args"].to_s[/--with-openssl-dir=([^\s\x27]+)/, 1]')"
  if [ -n "$openssl_dir" ]; then
    EXTCONF_ARGS+=("--with-openssl-dir=$openssl_dir")
  fi
fi
for row in "${EXTENSIONS[@]}"; do
  IFS='|' read -r gem extconfs extconf_arguments <<< "$row"
  wanted "$gem" || continue
  for extconf in $extconfs; do
    build_dir="$WORK_DIR/builds/$gem/${extconf//[\/.]/_}"
    mkdir -p "$build_dir"
    if ! (cd "$build_dir" && "$ENGINE_COMMAND" "$REPO_ROOT/gems/$gem/$extconf" ${EXTCONF_ARGS[@]+"${EXTCONF_ARGS[@]}"} $extconf_arguments && make &&
      make install sitearchdir="$WORK_DIR/extensions/$gem") > "$build_dir/build.log" 2>&1 < /dev/null; then
      cat "$build_dir/build.log" >&2
      echo "run_gem_suites.sh: building $gem's $extconf failed" >&2
      exit 2
    fi
  done
done
QUEUE="$WORK_DIR/queue.tsv"
ALONE_QUEUE="$WORK_DIR/alone_queue.tsv"
: > "$QUEUE"
for row in "${SUITES[@]}"; do
  IFS='|' read -r gem patterns arguments prepare <<< "$row"
  wanted "$gem" || continue
  if [ ! -d "$REPO_ROOT/gems/$gem/lib" ]; then
    echo "gems/$gem is missing, run: git submodule update --init gems/$gem" >&2
    exit 2
  fi
  if [ -f "$BUNDLES/${gem##*/}/Gemfile" ] && ! checked=$(BUNDLE_GEMFILE="$BUNDLES/${gem##*/}/Gemfile" BUNDLE_PATH="$(bundle_path_of "${gem##*/}")" bundle check 2>&1); then
    echo "$checked" >&2
    echo "the gems $gem's tests load are missing, run: scripts/install_gem_suite_gems.sh" >&2
    exit 2
  fi
  # Read without expanding, since the checkout's own spec/ would match.
  read -r -a pattern_list <<< "$patterns"
  files=$(for pattern in "${pattern_list[@]}"; do
    (cd "$REPO_ROOT/gems/$gem" && compgen -G "$pattern" || true) | sort
  done)
  if [ -n "${FILES:-}" ]; then
    files=$(for file in $files; do
      for held in $FILES; do
        if [ "$file" = "$held" ]; then echo "$file"; fi
      done
    done)
  fi
  [ -n "$files" ] || continue
  if one_at_a_time "$gem"; then
    printf '%s\t%s\t%s\t%s\n' "$gem" "$(echo $files)" "$arguments" "$prepare" >> "$QUEUE"
  else
    for file in $files; do
      if runs_alone "$gem/$file"; then
        printf '%s\t%s\t%s\t%s\n' "$gem" "$file" "$arguments" "$prepare" >> "$ALONE_QUEUE"
      else
        printf '%s\t%s\t%s\t%s\n' "$gem" "$file" "$arguments" "$prepare" >> "$QUEUE"
      fi
    done
  fi
done

# Runs one test file in a copy of its gem, writing what it printed next to
# it, and prints the file's name and its summary line.
run_one() {
  local gem="$1" file="$2" arguments="$3" prepare="$4"
  local name="$gem/$file"
  local log="$WORK_DIR/logs/${name//\//__}.txt"
  local run_dir="$WORK_DIR/runs/${name//\//__}/$gem"
  mkdir -p "$WORK_DIR/logs" "$run_dir"
  (cd "$REPO_ROOT/gems/$gem" && tar --exclude .git -cf - .) | (cd "$run_dir" && tar -xf -)
  local limit="$FILE_TIMEOUT"
  case "$name" in
    thread_safe/spec/thread_safe/cache_loops_spec.rb | rails/railties/test/application/configuration_test.rb | rails/railties/test/application/test_runner_test.rb) limit="$STRESS_FILE_TIMEOUT" ;;
    simplecov/spec/sandbox/* | rubocop/spec/rubocop/cli/* | rubocop/spec/rubocop/cli_spec.rb | rubocop/spec/rubocop/server/* | rails/railties/test/*) limit="$SANDBOX_FILE_TIMEOUT" ;;
  esac
  local command=("$ENGINE_COMMAND")
  # railties' generators write the shebang of an application's scripts from
  # the interpreter's bin directory, which names `ruby` for MRI. Metorex
  # started through the link in the work directory has a `ruby` there too.
  if [ "$ENGINE" = "metorex" ] && [ "$gem" = "rails/railties" ]; then
    command=("$WORK_DIR/bin/metorex")
  fi
  if [ -d "$WORK_DIR/extensions/$gem" ]; then
    arguments="-I $WORK_DIR/extensions/$gem $arguments"
    # A test that starts Ruby itself, as puma's start servers, finds them too.
    local RUBYLIB="$WORK_DIR/extensions/$gem${RUBYLIB:+:$RUBYLIB}"
    export RUBYLIB
  fi
  (
    cd "$run_dir"
    if [ -f "$BUNDLES/${gem##*/}/Gemfile" ]; then
      export BUNDLE_GEMFILE="$BUNDLES/${gem##*/}/Gemfile" BUNDLE_PATH="$(bundle_path_of "${gem##*/}")"
      # A Gemfile that takes the gem from GEM_SUITE_CHECKOUT, as puma's
      # does, takes it from this copy, and runs from a copy of its own, since
      # Bundler rewrites the lockfile when the gem's path changes.
      if grep -q GEM_SUITE_CHECKOUT "$BUNDLE_GEMFILE"; then
        mkdir -p "$run_dir/../bundle"
        cp "$BUNDLE_GEMFILE" "$BUNDLE_GEMFILE.lock" "$run_dir/../bundle/"
        export BUNDLE_GEMFILE="$run_dir/../bundle/Gemfile" GEM_SUITE_CHECKOUT="$(pwd -P)"
      fi
      # The helpers compare the Gemfile's directory with the checkout's
      # path as the working directory gives it, with links resolved.
      if appraised "$gem"; then
        mkdir -p gemfiles
        cp "$BUNDLE_GEMFILE" gemfiles/suite.gemfile
        cp "$BUNDLE_GEMFILE.lock" gemfiles/suite.gemfile.lock
        export BUNDLE_GEMFILE="$(pwd -P)/gemfiles/suite.gemfile"
      fi
    fi
    if [ "$prepare" != "$NO_PREPARE" ]; then
      "${command[@]}" "$prepare" > "$log" 2>&1 < /dev/null
    fi
    # The file runs in a process group of its own, and the whole group is
    # stopped when it ends or runs out of time, so a process a test started
    # and left behind does not keep running into the next files.
    # shellcheck disable=SC2086
    perl -e '
      my $limit = shift;
      my $pid = fork;
      if ($pid == 0) { setpgrp(0, 0); exec @ARGV or exit 127 }
      $SIG{ALRM} = sub { kill "KILL", -$pid; waitpid($pid, 0); exit 142 };
      alarm $limit;
      waitpid($pid, 0);
      my $status = $?;
      kill "KILL", -$pid;
      exit($status >> 8);
    ' "$limit" "${command[@]}" $arguments "$file" >> "$log" 2>&1 < /dev/null
  ) || true
  local summary
  summary=$(sed 's/\x1b\[[0-9;]*m//g' "$log" | grep -E '^[0-9]+ (tests|runs|examples?), ' | tail -1 || true)
  printf '%s\t%s\n' "$name" "${summary:-did not finish}"
}
# Runs each of the space-separated files a queue entry names, in turn.
run_files() {
  local gem="$1" files="$2" arguments="$3" prepare="$4" file
  for file in $files; do
    run_one "$gem" "$file" "$arguments" "$prepare"
  done
}
export -f run_one run_files appraised
NO_PREPARE=none
export -f bundle_path_of
export APPRAISED ENGINE_COMMAND MRI WORK_DIR REPO_ROOT BUNDLES GEM_BUNDLES METOREX FILE_TIMEOUT SANDBOX_FILE_TIMEOUT STRESS_FILE_TIMEOUT ENGINE NO_PREPARE
# net-imap's helper measures coverage with SimpleCov unless told not to.
export SIMPLECOV_DISABLE=1
# A test that omits itself under CI would count differently there than in
# the recorded runs.
unset CI
# On macOS, a forked child that loads a library using the Objective-C
# runtime aborts, as railties' isolated tests do when they load libvips,
# unless this is set before the process starts.
if [ "$(uname)" = Darwin ]; then
  export OBJC_DISABLE_INITIALIZE_FORK_SAFETY=YES
fi
# Minitest and RSpec run a file's tests in an order drawn from this seed,
# so both engines run them in the same order and a test that depends on
# another counts the same under each.
export SEED="${SEED:-1}"

RESULTS="$WORK_DIR/results.tsv"
while IFS=$'\t' read -r gem file arguments prepare; do
  # BSD xargs drops an empty argument, so a row with no prepare script
  # passes NO_PREPARE in its place.
  printf '%s\0%s\0%s\0%s\0' "$gem" "$file" "$arguments" "${prepare:-$NO_PREPARE}"
done < "$QUEUE" | xargs -0 -n 4 -P "$JOBS" bash -c 'run_files "$@"' _ > "$RESULTS"
if [ -f "$ALONE_QUEUE" ]; then
  while IFS=$'\t' read -r gem file arguments prepare; do
    run_files "$gem" "$file" "$arguments" "${prepare:-$NO_PREPARE}" >> "$RESULTS" < /dev/null
  done < "$ALONE_QUEUE"
fi
if [ -n "${LOG_DIR:-}" ]; then
  mkdir -p "$LOG_DIR"
  cp "$WORK_DIR"/logs/*.txt "$LOG_DIR/"
fi
if [ -n "${RECORD:-}" ]; then
  ruby "$REPO_ROOT/scripts/suite_results.rb" record "$ENGINE" "$RESULTS"
fi
checked=0
if [ "$ENGINE" = "metorex" ] && [ -n "${CHECK:-}" ]; then
  echo "Files whose counts differ from the recorded ones:"
  ruby "$REPO_ROOT/scripts/suite_results.rb" regressions "$RESULTS" || checked=1
elif [ "$ENGINE" = "metorex" ]; then
  echo "Files whose counts differ from MRI's:"
  ruby "$REPO_ROOT/scripts/suite_results.rb" differences "$RESULTS" || true
fi

files=0
unfinished=0
while IFS=$'\t' read -r name summary; do
  files=$((files + 1))
  if [ "$summary" = "did not finish" ]; then
    unfinished=$((unfinished + 1))
    printf 'did not finish: %s\n' "$name"
  fi
done < <(sort "$RESULTS")
printf '%s files, %s did not finish\n' "$files" "$unfinished"
exit "$checked"
