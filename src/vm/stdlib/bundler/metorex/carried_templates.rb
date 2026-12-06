# Added by metorex's scripts/vendor_bundler.rb: Bundler reads its templates
# from a directory beside its own files, and metorex carries them inside the
# interpreter, so each is written to a directory of the user's own when
# it is missing there, and read from there.
require "fileutils"
require "tmpdir"

module Bundler
  module CarriedTemplates
    def self.path(relative)
      File.join(root, relative)
    end

    def self.root
      @root ||= begin
        root = File.join(Dir.tmpdir, "metorex-#{Process.uid}", "bundler-4.0.20")
        __carried_gem_data__("bundler").each do |path, text|
          file = File.join(root, path)
          next if File.file?(file)
          FileUtils.mkdir_p(File.dirname(file))
          writing = "#{file}.#{Process.pid}"
          File.binwrite(writing, text)
          File.rename(writing, file)
        end
        root
      end
    end
  end
end
