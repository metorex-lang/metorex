# Prints what Metorex carries that upstream has moved past. What is behind is
# a report for choosing when to move, so the script exits 0 either way:
#
# - the newest Ruby release on cache.ruby-lang.org, against the version
#   `metorex -v` reports, which the bundled and default gems the vendor
#   scripts take follow
# - the newest commit of ruby/spec, ruby/mspec, and ruby-bench, against
#   their submodules' commits
# - for each gem whose repository is a submodule under gems/, against the
#   release tag the submodule is at, the version the newest Ruby release
#   ships for a bundled or default gem, and the newest release on
#   rubygems.org for the rest
# - the newest release on rubygems.org of diff-lcs that rspec-expectations'
#   gemspec allows, against the version scripts/rspec_suite/Gemfile.lock pins
#
#   ruby scripts/check_versions.rb
#
# scripts/update_submodules.rb moves what this lists.

require "json"
require "zlib"
require "net/http"
require "rubygems"
require "uri"

module VersionCheck
  RUBY_RELEASES = "https://cache.ruby-lang.org/pub/ruby/index.txt"

  # Submodules followed by commit, with the GitHub repository each comes from.
  FOLLOWED_BY_COMMIT = {
    "ruby/spec" => "ruby/spec",
    "ruby/mspec" => "ruby/mspec",
    "benchmarks/ruby-bench" => "ruby/ruby-bench"
  }.freeze

  # Submodules whose repository releases more than one gem, or whose gem is
  # named differently, with the file under the submodule each gem's version
  # is read from. A submodule missing here releases the gem it is named for,
  # at the tag its commit carries.
  VERSION_FILES = {
    "rspec" => {
      "rspec-core" => "rspec-core/lib/rspec/core/version.rb",
      "rspec-expectations" => "rspec-expectations/lib/rspec/expectations/version.rb",
      "rspec-mocks" => "rspec-mocks/lib/rspec/mocks/version.rb",
      "rspec-support" => "rspec-support/lib/rspec/support/version.rb"
    },
    "aws-sdk-ruby" => %w[aws-sdk-core aws-sigv4 aws-partitions aws-eventstream aws-sdk-s3 aws-sdk-kms]
      .to_h { |gem| [gem, "gems/#{gem}/VERSION"] },
    "json" => { "json" => "lib/json/version.rb" }
  }.freeze

  # The default gems under gems/, with the file in Ruby's source tree that
  # names the version a release ships. A bundled gem's version is in
  # gems/bundled_gems there.
  DEFAULT_GEMS = { "json" => "ext/json/lib/json/version.rb" }.freeze

  # Gems carried at the version a lockfile pins rather than from a submodule,
  # with the gemspec whose requirement on the gem limits the versions taken.
  LOCKED = {
    "diff-lcs" => {
      lockfile: "scripts/rspec_suite/Gemfile.lock",
      required_by: "gems/rspec/rspec-expectations/rspec-expectations.gemspec"
    }
  }.freeze

  # What is behind: the submodule at `path`, or for Ruby and a locked gem
  # none, with the gem or repository `name`, the version or commit carried,
  # and the one to move to. `source` says where the target came from.
  Behind = Struct.new(:path, :name, :carried, :target, :source) do
    def to_s
      case source
      when :ruby then "Ruby #{carried} carried, #{target} released"
      when :commit then "#{path} at #{carried[0, 12]}, #{name} at #{target[0, 12]}"
      when :shipped then "#{name} #{carried} carried, #{target} shipped with the newest Ruby"
      else "#{name} #{carried} carried, #{target} released"
      end
    end
  end

  # A release number in a tag such as `v1.2.3`, `rspec-core-v3.13.6`, or
  # `releases/v1.13.0`.
  RELEASE_NUMBER = /(\d+(?:\.\d+)+)/

  module_function

  # Each thing behind in the checkout at `root`, with `fetch` answering the
  # body of a URL, and `remote_tags` answering what `git ls-remote --tags`
  # prints for a submodule cloned without its tags.
  def behind(root, fetch, remote_tags = method(:remote_tags_from_git))
    newest_ruby = newest_ruby(fetch)
    ruby_behind(root, newest_ruby) + commits_behind(root, fetch) +
      gems_behind(root, fetch, shipped_with(newest_ruby, fetch), remote_tags) + locked_behind(root, fetch)
  end

  def newest_ruby(fetch)
    released = fetch.call(RUBY_RELEASES).scan(/ruby-(\d+\.\d+\.\d+)\.tar\.gz/).flatten
    released.max_by { |version| Gem::Version.new(version) }
  end

  def ruby_behind(root, newest)
    carried = File.read(File.join(root, "src/lib.rs"))[/DEFAULT_RUBY_VERSION: &str = "([^"]+)"/, 1]
    return [] if Gem::Version.new(carried) >= Gem::Version.new(newest)

    [Behind.new(nil, "ruby", carried, newest, :ruby)]
  end

  # The bundled and default gems the Ruby release `version` ships, with the
  # version of each.
  def shipped_with(version, fetch)
    source = "https://raw.githubusercontent.com/ruby/ruby/v#{version}"
    bundled = fetch.call("#{source}/gems/bundled_gems").lines.filter_map do |line|
      name, shipped = line.split
      [name, shipped] if name && !name.start_with?("#")
    end
    defaults = DEFAULT_GEMS.map do |name, file|
      [name, fetch.call("#{source}/#{file}")[RELEASE_NUMBER, 1]]
    end
    (bundled + defaults).to_h
  end

  def commits_behind(root, fetch)
    FOLLOWED_BY_COMMIT.filter_map do |path, repository|
      carried = submodule_commit(root, path)
      newest = JSON.parse(fetch.call("https://api.github.com/repos/#{repository}/commits/HEAD")).fetch("sha")
      next if carried == newest

      Behind.new(path, repository, carried, newest, :commit)
    end
  end

  def gems_behind(root, fetch, shipped, remote_tags)
    submodules(root).grep(%r{\Agems/}).flat_map do |path|
      name = path.delete_prefix("gems/")
      carried_versions(root, path, name, remote_tags).filter_map do |gem, carried|
        if (with_ruby = shipped[gem])
          next if Gem::Version.new(carried) >= Gem::Version.new(with_ruby)

          Behind.new(path, gem, carried, with_ruby, :shipped)
        else
          released_behind(path, gem, carried, fetch)
        end
      end
    end
  end

  def locked_behind(root, fetch)
    LOCKED.filter_map do |gem, locked|
      carried = File.read(File.join(root, locked[:lockfile]))[/^    #{Regexp.escape(gem)} \(([^)]+)\)$/, 1]
      allowed = requirement(File.read(File.join(root, locked[:required_by])), gem)
      releases = JSON.parse(fetch.call("https://rubygems.org/api/v1/versions/#{gem}.json"))
      newest = releases.map { |release| Gem::Version.new(release.fetch("number")) }
        .reject(&:prerelease?).select { |version| allowed.satisfied_by?(version) }.max
      next if newest.nil? || Gem::Version.new(carried) >= newest

      Behind.new(nil, gem, carried, newest.to_s, :released)
    end
  end

  # The requirement a gemspec's source places on `gem`.
  def requirement(gemspec, gem)
    line = gemspec[/add_(?:runtime_)?dependency\s*\(?\s*["']#{Regexp.escape(gem)}["'](.*)$/, 1].to_s
    Gem::Requirement.new(*line.scan(/["']([^"']+)["']/).flatten)
  end

  def released_behind(path, gem, carried, fetch)
    newest = JSON.parse(fetch.call("https://rubygems.org/api/v1/gems/#{gem}.json")).fetch("version")
    return if Gem::Version.new(carried) >= Gem::Version.new(newest)

    Behind.new(path, gem, carried, newest, :released)
  end

  # Each gem the submodule at `path` releases, with the version it is at.
  def carried_versions(root, path, name, remote_tags)
    if (files = VERSION_FILES[name])
      files.to_h do |gem, file|
        [gem, File.read(File.join(root, path, file))[RELEASE_NUMBER, 1]]
      end
    else
      { name => tagged_version(root, path, remote_tags) }
    end
  end

  # The highest release among the tags on the submodule's commit, leaving out
  # prereleases such as `v1.1.3.rc1` beside `v1.1.3`. A checkout that fetched
  # none of the tags on the commit reads them from the remote.
  def tagged_version(root, path, remote_tags)
    commit = submodule_commit(root, path)
    released = released_on(tags(root, path), commit)
    released = released_on(listed_tags(remote_tags.call(root, path)), commit) if released.empty?
    raise "#{path}: no release tag on #{commit}" if released.empty?

    released.max.to_s
  end

  # The release versions among `found` tags that name `commit`.
  def released_on(found, commit)
    found.filter_map { |tag, tagged| tag[RELEASE_NUMBER, 1] if tagged == commit }
      .map { |version| Gem::Version.new(version) }.reject(&:prerelease?)
  end

  # The submodule paths .gitmodules lists.
  def submodules(root)
    File.read(File.join(root, ".gitmodules")).scan(/^\s*path = (.+)$/).flatten
  end

  # The directory git keeps the submodule at `path` in.
  def git_dir(root, path)
    dot_git = File.join(root, path, ".git")
    if File.file?(dot_git)
      File.expand_path(File.read(dot_git)[/gitdir: (.+)/, 1], File.join(root, path))
    else
      File.join(root, ".git/modules", path)
    end
  end

  # The commit the submodule's HEAD names, following a branch it is on to the
  # commit the branch names.
  def submodule_commit(root, path)
    dir = git_dir(root, path)
    head = File.read(File.join(dir, "HEAD")).strip
    branch = head[/\Aref: (.+)\z/, 1]
    return head unless branch

    loose = File.join(dir, branch)
    return File.read(loose).strip if File.exist?(loose)

    File.foreach(File.join(dir, "packed-refs")).find { |line| line.strip.end_with?(" #{branch}") }.split.first
  end

  # Each tag of the submodule, with the commit it names, read from the packed
  # refs, where a `^` line names the commit of the annotated tag above it,
  # and from the loose refs under refs/tags.
  def tags(root, path)
    dir = git_dir(root, path)
    found = []
    packed = File.join(dir, "packed-refs")
    if File.exist?(packed)
      File.foreach(packed, chomp: true) do |line|
        if line.start_with?("^")
          found << [found.last[0], line.delete_prefix("^")] if found.any?
        elsif (tag = line[%r{\A\h+ refs/tags/(.+)\z}, 1])
          found << [tag, line.split.first]
        end
      end
    end
    loose = File.join(dir, "refs/tags")
    Dir.glob("**/*", base: loose).each do |tag|
      file = File.join(loose, tag)
      found << [tag, peeled(dir, File.read(file).strip)] if File.file?(file)
    end
    found
  end

  # Each tag in what `git ls-remote --tags` printed, with the commit it
  # names, which a `^{}` line gives for an annotated tag.
  def listed_tags(listed)
    listed.lines(chomp: true).each_with_object({}) do |line, found|
      sha, ref = line.split("\t")
      tag = ref.delete_prefix("refs/tags/")
      if tag.end_with?("^{}")
        found[tag.delete_suffix("^{}")] = sha
      else
        found[tag] ||= sha
      end
    end.to_a
  end

  # What `git ls-remote --tags` prints for the submodule at `path`.
  def remote_tags_from_git(root, path)
    IO.popen(["git", "-C", File.join(root, path), "ls-remote", "--tags", "origin"], &:read)
  end

  # The commit `sha` names, following an annotated tag object to the commit
  # it tags. A loose object is read from the objects directory. One in a pack
  # is left to git, and a sha with no object found stays as it is.
  def peeled(dir, sha)
    loose = File.join(dir, "objects", sha[0, 2], sha[2..])
    if File.file?(loose)
      header, body = Zlib::Inflate.inflate(File.binread(loose)).split("\0", 2)
      return header.start_with?("tag ") ? peeled(dir, body[/\Aobject (\h+)/, 1]) : sha
    end
    return sha unless Dir.exist?(File.join(dir, "objects/pack"))

    commit = IO.popen(["git", "--git-dir", dir, "rev-parse", "--verify", "-q", "#{sha}^{commit}"], &:read).strip
    commit.empty? ? sha : commit
  end

  def fetch_from_network(url)
    uri = URI(url)
    request = Net::HTTP::Get.new(uri)
    request["User-Agent"] = "metorex-check-versions"
    response = Net::HTTP.start(uri.host, uri.port, use_ssl: true) { |http| http.request(request) }
    raise "#{url}: #{response.code}" unless response.is_a?(Net::HTTPSuccess)

    response.body
  end
end

if $PROGRAM_NAME == __FILE__
  behind = VersionCheck.behind(File.expand_path("..", __dir__), VersionCheck.method(:fetch_from_network))
  puts behind
end
