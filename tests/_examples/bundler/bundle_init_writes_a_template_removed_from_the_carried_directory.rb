# A cleaner of old temporary files can leave the directory Bundler's carried
# templates are written to with some of them gone. `bundle init` writes the
# missing Gemfile template again, and leaves a template still there as it is.
require "tmpdir"

Dir.mktmpdir do |temporary|
  ENV["TMPDIR"] = temporary
  require "bundler"
  require "bundler/cli"
  require "stringio"

  root = File.join(Dir.tmpdir, "metorex-#{Process.uid}", "bundler-#{Bundler::VERSION}")
  kept = File.join(root, "templates", "Executable")
  FileUtils.mkdir_p(File.dirname(kept))
  File.write(kept, "left in place\n")

  Dir.mktmpdir do |project|
    Dir.chdir(project) do
      said = StringIO.new
      $stdout = said
      Bundler::CLI.start(["init"])
      $stdout = STDOUT
      puts said.string.sub(File.realpath(project), "DIRECTORY")
      puts File.read("Gemfile")
    end
  end
  print File.read(kept)
  p Dir.children(File.join(root, "templates")).grep(/\.\d+\z/)
end
