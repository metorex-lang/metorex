require "rubygems"
require "tmpdir"
require "fileutils"
require "rbconfig"

# A gem whose own lib directory holds the library MRI built when it was
# installed, as installing a gem copies it there, and whose loader puts that
# directory first on the load path, as http_parser.rb's does. The library
# metorex builds from the gem's source is the one loaded.
def answer_source(answer)
  <<~C
    #include <ruby.h>

    static VALUE built_by(VALUE self) { return rb_str_new_cstr("#{answer}"); }

    void Init_answer(void) {
      rb_define_module_function(rb_define_module("Answer"), "built_by", built_by, 0);
    }
  C
end

Dir.mktmpdir do |home|
  gem_dir = File.join(home, "gems", "answer-1.0.0")
  ext_dir = File.join(gem_dir, "ext", "answer")
  lib_dir = File.join(gem_dir, "lib")
  FileUtils.mkdir_p(ext_dir)
  FileUtils.mkdir_p(lib_dir)
  File.write(File.join(ext_dir, "extconf.rb"), "require \"mkmf\"\ncreate_makefile \"answer\"\n")
  File.write(File.join(ext_dir, "answer.c"), answer_source("the build for metorex"))
  File.write(File.join(lib_dir, "answer_loader.rb"), <<~RUBY)
    $LOAD_PATH.unshift __dir__
    require "answer"
  RUBY

  # The copy in lib stands in for the one MRI built.
  Dir.mktmpdir do |elsewhere|
    File.write(File.join(elsewhere, "extconf.rb"), "require \"mkmf\"\ncreate_makefile \"answer\"\n")
    File.write(File.join(elsewhere, "answer.c"), answer_source("the copy in lib"))
    system(Gem.ruby, "extconf.rb", chdir: elsewhere, out: File::NULL, err: File::NULL)
    system("make", chdir: elsewhere, out: File::NULL, err: File::NULL)
    FileUtils.cp(File.join(elsewhere, "answer.#{RbConfig::CONFIG["DLEXT"]}"), lib_dir)
  end

  spec = Gem::Specification.new do |gem|
    gem.name = "answer"
    gem.version = "1.0.0"
    gem.summary = "Says which build answered"
    gem.authors = ["Example"]
    gem.extensions = ["ext/answer/extconf.rb"]
    gem.require_paths = ["lib"]
  end
  FileUtils.mkdir_p(File.join(home, "specifications"))
  File.write(File.join(home, "specifications", "answer-1.0.0.gemspec"), spec.to_ruby)

  program = "gem \"answer\"; require \"answer_loader\"; puts Answer.built_by"
  environment = { "GEM_HOME" => home, "GEM_PATH" => home }
  puts IO.popen(environment, [Gem.ruby, "-e", program], err: [:child, :out], &:read)
end
