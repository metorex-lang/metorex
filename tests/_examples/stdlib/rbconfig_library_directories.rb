require "rbconfig"

prefix = RbConfig::CONFIG["rubylibprefix"]
p prefix.start_with?(RbConfig::CONFIG["prefix"] + "/lib/")
p RbConfig::CONFIG["rubylibdir"] == File.join(prefix, RbConfig::CONFIG["ruby_version"])
p File.expand_path(prefix) == prefix
p RbConfig::CONFIG["libdir"] == File.join(RbConfig::CONFIG["exec_prefix"], "lib")
p prefix.start_with?(RbConfig::CONFIG["libdir"] + "/")
p RbConfig::CONFIG["rubyarchdir"] == File.join(RbConfig::CONFIG["rubylibdir"], RbConfig::CONFIG["arch"])
p RbConfig::CONFIG["archdir"] == RbConfig::CONFIG["rubyarchdir"]
