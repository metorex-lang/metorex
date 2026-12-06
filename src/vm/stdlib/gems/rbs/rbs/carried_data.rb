# Added by metorex's scripts/vendor_gems.rb: rbs reads the signatures of
# Ruby's core and standard library from directories beside its own, and
# metorex carries them inside the interpreter, so each is written, when it is
# missing, to a directory of the user's own and read from there.
require "fileutils"
require "tmpdir"

module RBS
  module CarriedData
    def self.root
      @root ||= begin
        root = File.join(Dir.tmpdir, "metorex-#{Process.uid}", "rbs-3.10.0")
        __carried_gem_data__("rbs").each do |path, text|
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
