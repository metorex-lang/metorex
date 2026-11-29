# A feature whose name holds a dot that is not one of require's endings is
# looked for with those endings added, so `cool.io_ext` finds
# `cool.io_ext.rb`.
$LOAD_PATH.unshift File.join(__dir__, "dotted_feature_names")

p $LOAD_PATH.resolve_feature_path("cool.io_ext").then { |kind, path| [kind, File.basename(path)] }
require "cool.io_ext"
require "settings.v2"
p require("cool.io_ext")
p $LOAD_PATH.resolve_feature_path("cool.io_ext.rb").then { |kind, path| [kind, File.basename(path)] }
