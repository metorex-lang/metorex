require "json"
require "tmpdir"
require "fileutils"
require_relative "../../../scripts/check_versions"

# A checkout holding Ruby 4.0.10, ruby/spec and ruby/mspec at upstream's
# commits, ruby-bench on a branch behind upstream, a bundled gem at the
# version Ruby ships, rspec's four gems read from their version files, rack
# behind its newest release at a loose annotated tag, thor cloned with an
# older tag and not the one on its commit, which the remote lists, and
# diff-lcs pinned by a lockfile, below 2.0 as rspec-expectations' gemspec
# requires.
Dir.mktmpdir do |root|
  write = lambda do |path, text|
    FileUtils.mkdir_p(File.dirname(File.join(root, path)))
    File.write(File.join(root, path), text)
  end
  write.call("src/lib.rs", "pub const DEFAULT_RUBY_VERSION: &str = \"4.0.10\";\n")
  write.call(".gitmodules", %w[ruby/spec ruby/mspec benchmarks/ruby-bench gems/minitest gems/rspec gems/rack gems/thor]
    .map { |path| "[submodule \"#{path}\"]\n\tpath = #{path}\n" }.join)
  write.call(".git/modules/ruby/spec/HEAD", "#{"a" * 40}\n")
  write.call(".git/modules/ruby/mspec/HEAD", "#{"b" * 40}\n")
  write.call(".git/modules/benchmarks/ruby-bench/HEAD", "ref: refs/heads/main\n")
  write.call(".git/modules/benchmarks/ruby-bench/packed-refs", "#{"c" * 40} refs/heads/main\n")
  write.call(".git/modules/gems/minitest/HEAD", "#{"d" * 40}\n")
  write.call(".git/modules/gems/minitest/refs/tags/v6.0.0", "#{"d" * 40}\n")
  write.call(".git/modules/gems/rack/HEAD", "#{"4" * 40}\n")
  write.call(".git/modules/gems/rack/packed-refs",
    "#{"f" * 40} refs/tags/v3.2.8\n^#{"e" * 40}\n#{"f" * 40} refs/tags/v3.2.8.rc1\n^#{"e" * 40}\n")
  tag_body = "object #{"4" * 40}\ntype commit\ntag v3.2.9\ntagger Rack <rack@example.com> 0 +0000\n\nRack 3.2.9\n"
  write.call(".git/modules/gems/rack/refs/tags/v3.2.9", "#{"5" * 40}\n")
  FileUtils.mkdir_p(File.join(root, ".git/modules/gems/rack/objects/55"))
  File.binwrite(File.join(root, ".git/modules/gems/rack/objects/55/#{"5" * 38}"),
    Zlib::Deflate.deflate("tag #{tag_body.bytesize}\0#{tag_body}"))
  write.call(".git/modules/gems/thor/HEAD", "#{"6" * 40}\n")
  write.call(".git/modules/gems/thor/refs/tags/v1.3.2", "#{"2" * 40}\n")
  listed_for_thor = "#{"2" * 40}\trefs/tags/v1.3.2\n#{"7" * 40}\trefs/tags/v1.4.0\n" \
    "#{"6" * 40}\trefs/tags/v1.4.0^{}\n#{"6" * 40}\trefs/tags/v1.4.0.rc1\n"
  remote_tags = lambda do |checkout, path|
    raise "#{path} has its tags" unless checkout == root && path == "gems/thor"

    listed_for_thor
  end
  { "core" => "3.13.6", "expectations" => "3.13.5", "mocks" => "3.13.6", "support" => "3.13.6" }.each do |part, version|
    write.call("gems/rspec/rspec-#{part}/lib/rspec/#{part}/version.rb", "STRING = '#{version}'\n")
  end
  write.call("scripts/rspec_suite/Gemfile.lock", "GEM\n  specs:\n    diff-lcs (1.6.2)\n")
  write.call("gems/rspec/rspec-expectations/rspec-expectations.gemspec",
    "  s.add_runtime_dependency \"diff-lcs\", \">= 1.2.0\", \"< 2.0\"\n")

  recorded = {
    "https://cache.ruby-lang.org/pub/ruby/index.txt" =>
      "name\turl\nruby-4.0.9.tar.gz\tx\nruby-4.0.10.tar.gz\tx\nruby-4.0.10-preview1.tar.gz\tx\n",
    "https://raw.githubusercontent.com/ruby/ruby/v4.0.10/gems/bundled_gems" => "# gem version\nminitest 6.0.0 https://x\n",
    "https://raw.githubusercontent.com/ruby/ruby/v4.0.10/ext/json/lib/json/version.rb" => "VERSION = '2.18.3'\n",
    "https://api.github.com/repos/ruby/spec/commits/HEAD" => JSON.generate(sha: "a" * 40),
    "https://api.github.com/repos/ruby/mspec/commits/HEAD" => JSON.generate(sha: "b" * 40),
    "https://api.github.com/repos/ruby/ruby-bench/commits/HEAD" => JSON.generate(sha: "9" * 40)
  }
  { "rspec-core" => "3.13.7", "rspec-expectations" => "3.13.5", "rspec-mocks" => "3.13.9",
    "rspec-support" => "3.13.6", "rack" => "3.2.10", "thor" => "1.4.1" }.each do |gem, version|
    recorded["https://rubygems.org/api/v1/gems/#{gem}.json"] = JSON.generate(name: gem, version: version)
  end
  recorded["https://rubygems.org/api/v1/versions/diff-lcs.json"] = JSON.generate(
    [{ number: "2.0.0" }, { number: "1.6.4.beta1" }, { number: "1.6.3" }, { number: "1.6.2" }]
  )

  puts VersionCheck.behind(root, recorded.method(:fetch), remote_tags)
end
