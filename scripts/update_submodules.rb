# Moves each submodule scripts/check_versions.rb lists as behind to the
# release or commit it names, and relocks each gem a lockfile pins, printing
# every command before it runs. With names given, only the submodules at
# those paths and the gems of those names move.
#
#   ruby scripts/update_submodules.rb [PATH_OR_GEM...]
#
# A submodule that releases one gem moves to the release tag of the version
# named. One that releases several, as gems/rspec does, moves to the tag
# among theirs whose commit holds the others. One whose gems have no tags, as
# gems/aws-sdk-ruby's do not, moves to the newest commit of its default
# branch. A Ruby release is listed and left to the steps that take one.

require_relative "check_versions"

module SubmoduleUpdate
  module_function

  def run(*command)
    puts command.grep(String).join(" ")
    system(*command) || abort("failed: #{command.join(" ")}")
  end

  def output(*command)
    IO.popen(command, &:read).tap { abort("failed: #{command.join(" ")}") unless $?.success? }
  end

  # The tag in `path` naming release `version` of `gem`, preferring one that
  # names the gem, as `rspec-mocks-v3.13.9` does.
  def release_tag(path, gem, version)
    tags = output("git", "-C", path, "tag", "-l").split
    named = tags.select { |tag| tag[VersionCheck::RELEASE_NUMBER, 1] == version }
    named.find { |tag| tag.include?(gem) } || named.first
  end

  def contains?(path, ancestor, descendant)
    system("git", "-C", path, "merge-base", "--is-ancestor", ancestor, descendant)
  end

  def move(path, entries)
    run("git", "-C", path, "fetch", "--tags", "--force", "origin")
    if entries.first.source == :commit
      run("git", "-C", path, "checkout", entries.first.target)
      return
    end
    tags = entries.filter_map { |entry| release_tag(path, entry.name, entry.target) }
    if tags.empty?
      run("git", "-C", path, "remote", "set-head", "origin", "--auto")
      run("git", "-C", path, "checkout", "origin/HEAD")
      return
    end
    holding_all = tags.find { |tag| tags.all? { |other| contains?(path, other, tag) } }
    abort "#{path}: no tag among #{tags.join(", ")} holds the others" unless holding_all
    run("git", "-C", path, "checkout", holding_all)
  end

  def relock(entry)
    locked = VersionCheck::LOCKED.fetch(entry.name)
    gemfile = File.join(File.dirname(locked[:lockfile]), "Gemfile")
    run({ "BUNDLE_GEMFILE" => gemfile }, "bundle", "lock", "--update", entry.name)
  end
end

root = File.expand_path("..", __dir__)
Dir.chdir(root)
wanted = ARGV
behind = VersionCheck.behind(root, VersionCheck.method(:fetch_from_network))
behind = behind.select { |entry| wanted.include?(entry.path) || wanted.include?(entry.name) } if wanted.any?

behind.each { |entry| puts entry }
behind.select { |entry| entry.source == :ruby }.each do |entry|
  puts "Ruby #{entry.target} is taken by rerunning the vendor scripts on its source tree"
end
behind.select(&:path).group_by(&:path).each { |path, entries| SubmoduleUpdate.move(path, entries) }
behind.select { |entry| entry.path.nil? && entry.source != :ruby }.each { |entry| SubmoduleUpdate.relock(entry) }
