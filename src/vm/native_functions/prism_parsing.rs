// Prism's parser, which build.rs compiles in from vendor/prism, as the native
// functions prism's Ruby library is handed its serialized results by.

use super::*;
use crate::object::{OptionView, View};
use std::os::raw::{c_char, c_int, c_void};

type FgetsCallback = unsafe extern "C" fn(*mut c_char, c_int, *mut c_void) -> *mut c_char;
type FeofCallback = unsafe extern "C" fn(*mut c_void) -> c_int;

unsafe extern "C" {
    fn pm_version() -> *const c_char;
    fn pm_buffer_sizeof() -> usize;
    fn pm_buffer_init(buffer: *mut c_void) -> bool;
    fn pm_buffer_value(buffer: *const c_void) -> *const c_char;
    fn pm_buffer_length(buffer: *const c_void) -> usize;
    fn pm_buffer_free(buffer: *mut c_void);
    fn pm_serialize_parse(buffer: *mut c_void, source: *const u8, size: usize, data: *const c_char);
    fn pm_serialize_lex(buffer: *mut c_void, source: *const u8, size: usize, data: *const c_char);
    fn pm_serialize_parse_lex(
        buffer: *mut c_void,
        source: *const u8,
        size: usize,
        data: *const c_char,
    );
    fn pm_serialize_parse_comments(
        buffer: *mut c_void,
        source: *const u8,
        size: usize,
        data: *const c_char,
    );
    fn pm_serialize_parse_stream(
        buffer: *mut c_void,
        stream: *mut c_void,
        stream_fgets: FgetsCallback,
        stream_feof: FeofCallback,
        data: *const c_char,
    );
    fn pm_parse_success_p(source: *const u8, size: usize, data: *const c_char) -> bool;
    fn pm_string_query_local(source: *const u8, length: usize, encoding: *const c_char) -> c_int;
    fn pm_string_query_constant(source: *const u8, length: usize, encoding: *const c_char)
    -> c_int;
    fn pm_string_query_method_name(
        source: *const u8,
        length: usize,
        encoding: *const c_char,
    ) -> c_int;
}

/// A `pm_buffer_t`, held as the bytes Prism says it takes, and freed when it
/// is dropped.
struct PrismBuffer {
    storage: Vec<u64>,
}

impl PrismBuffer {
    fn new() -> Self {
        let words = unsafe { pm_buffer_sizeof() }.div_ceil(std::mem::size_of::<u64>());
        let mut made = PrismBuffer {
            storage: vec![0; words.max(1)],
        };
        unsafe { pm_buffer_init(made.pointer()) };
        made
    }

    fn pointer(&mut self) -> *mut c_void {
        self.storage.as_mut_ptr().cast()
    }

    fn bytes(&mut self) -> Vec<u8> {
        let buffer = self.pointer();
        unsafe {
            let length = pm_buffer_length(buffer);
            if length == 0 {
                return Vec::new();
            }
            std::slice::from_raw_parts(pm_buffer_value(buffer).cast::<u8>(), length).to_vec()
        }
    }
}

impl Drop for PrismBuffer {
    fn drop(&mut self) {
        unsafe { pm_buffer_free(self.pointer()) };
    }
}

/// What a stream being parsed is read through: the VM that calls `gets` and
/// `eof?` on it, the text read so far, and an error raised while reading.
struct StreamReading<'vm> {
    vm: &'vm mut VirtualMachine,
    stream: Object,
    position: Position,
    source: Vec<u8>,
    error: Option<MetorexError>,
}

/// `fgets` for Prism: the next line of the stream, at most `size - 1` bytes,
/// written into `string` with a NUL after it.
unsafe extern "C" fn read_stream_line(
    string: *mut c_char,
    size: c_int,
    stream: *mut c_void,
) -> *mut c_char {
    let reading = unsafe { &mut *stream.cast::<StreamReading>() };
    if reading.error.is_some() || size <= 1 {
        return std::ptr::null_mut();
    }
    let asked = Object::Int(i64::from(size - 1));
    match reading
        .vm
        .send_to_object(
            reading.stream.clone(),
            "gets",
            vec![asked],
            reading.position,
        )
        .as_ref()
        .map(Object::view)
    {
        Ok(View::String(line)) => {
            let bytes = crate::vm::native_methods::string_methods::binary_bytes(line);
            let length = bytes.len().min(size as usize - 1);
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), string.cast::<u8>(), length);
                *string.add(length) = 0;
            }
            reading.source.extend_from_slice(&bytes[..length]);
            string
        }
        Ok(_) => std::ptr::null_mut(),
        Err(error) => {
            reading.error = Some(error.clone());
            std::ptr::null_mut()
        }
    }
}

/// `feof` for Prism: whether the stream has nothing left.
unsafe extern "C" fn stream_at_end(stream: *mut c_void) -> c_int {
    let reading = unsafe { &mut *stream.cast::<StreamReading>() };
    if reading.error.is_some() {
        return 1;
    }
    match reading
        .vm
        .send_to_object(reading.stream.clone(), "eof?", Vec::new(), reading.position)
    {
        Ok(answer) => c_int::from(answer.is_truthy()),
        Err(error) => {
            reading.error = Some(error);
            1
        }
    }
}

/// The options Prism reads, or none when no options were packed.
fn options_pointer(options: &[u8]) -> *const c_char {
    if options.is_empty() {
        std::ptr::null()
    } else {
        options.as_ptr().cast()
    }
}

/// The bytes of a String argument.
fn string_bytes(argument: Option<&Object>, position: Position) -> Result<Vec<u8>, MetorexError> {
    match argument.view() {
        Some(View::String(text)) => Ok(crate::vm::native_methods::string_methods::binary_bytes(
            text,
        )),
        other => {
            let named = other.map_or("nil".to_string(), |held| held.type_name().to_string());
            Err(crate::vm::errors::simple_exception(
                "TypeError",
                &format!("wrong argument type {named} (expected String)"),
                position,
            ))
        }
    }
}

impl VirtualMachine {
    /// The native functions prism's Ruby library calls, by name.
    pub(crate) fn call_prism_function(
        &mut self,
        name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Object, MetorexError> {
        match name {
            "__prism_version__" => {
                let version = unsafe { std::ffi::CStr::from_ptr(pm_version()) };
                Ok(Object::string(version.to_string_lossy().into_owned()))
            }
            // `__prism_serialize__(kind, source, options)` answers what
            // Prism's serializer writes for one of its four readings.
            "__prism_serialize__" => {
                let kind = match arguments.first().view() {
                    Some(View::Symbol(kind)) => kind.as_str().to_string(),
                    _ => String::new(),
                };
                let serialize = match kind.as_str() {
                    "parse" => pm_serialize_parse,
                    "lex" => pm_serialize_lex,
                    "parse_lex" => pm_serialize_parse_lex,
                    "parse_comments" => pm_serialize_parse_comments,
                    _ => {
                        return Err(crate::vm::errors::simple_exception(
                            "ArgumentError",
                            &format!("unknown prism serialization: {kind}"),
                            position,
                        ));
                    }
                };
                let source = string_bytes(arguments.get(1), position)?;
                let options = string_bytes(arguments.get(2), position)?;
                let mut buffer = PrismBuffer::new();
                unsafe {
                    serialize(
                        buffer.pointer(),
                        source.as_ptr(),
                        source.len(),
                        options_pointer(&options),
                    )
                };
                Ok(crate::vm::native_methods::pack_format::bytes_to_string(
                    &buffer.bytes(),
                ))
            }
            // `__prism_serialize_stream__(stream, options)` reads the stream
            // a line at a time, as far as Prism asks, and answers the text it
            // read and the serialized parse of it.
            "__prism_serialize_stream__" => {
                let stream = arguments.first().cloned().unwrap_or(Object::Nil);
                let options = string_bytes(arguments.get(1), position)?;
                let mut buffer = PrismBuffer::new();
                let mut reading = StreamReading {
                    vm: self,
                    stream,
                    position,
                    source: Vec::new(),
                    error: None,
                };
                unsafe {
                    pm_serialize_parse_stream(
                        buffer.pointer(),
                        (&mut reading as *mut StreamReading).cast(),
                        read_stream_line,
                        stream_at_end,
                        options_pointer(&options),
                    )
                };
                if let Some(error) = reading.error {
                    return Err(error);
                }
                Ok(Object::array(vec![
                    crate::vm::native_methods::pack_format::bytes_to_string(&reading.source),
                    crate::vm::native_methods::pack_format::bytes_to_string(&buffer.bytes()),
                ]))
            }
            // `__prism_errors__(source, start_line, locals)` answers each
            // error prism finds in `source` read as `eval` reads it, as
            // [message, level, start offset, end offset, line], without loading
            // prism's Ruby library, which MRI's `eval` leaves unloaded.
            "__prism_errors__" => {
                let source = string_bytes(arguments.first(), position)?;
                let start_line = match arguments.get(1).view() {
                    Some(View::Int(line)) => line as i32,
                    _ => 1,
                };
                let locals: Vec<String> = match arguments.get(2).view() {
                    Some(View::Array(names)) => names
                        .borrow()
                        .iter()
                        .filter_map(|name| match name.view() {
                            View::String(text) => Some(text.as_str().to_string()),
                            View::Symbol(text) => Some(text.as_str().to_string()),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let options = serialized_options(&PrismReading {
                    start_line,
                    command_line: "",
                    main_script: false,
                    partial_script: false,
                    scopes: Some(&locals),
                    whole_file: false,
                });
                let mut buffer = PrismBuffer::new();
                // SAFETY: the buffer was initialized by `PrismBuffer::new`,
                // and the source and options live for the call.
                unsafe {
                    pm_serialize_parse(
                        buffer.pointer(),
                        source.as_ptr(),
                        source.len(),
                        options_pointer(&options),
                    )
                };
                let errors = errors_in(&buffer.bytes()).unwrap_or_default();
                Ok(Object::array(
                    errors
                        .into_iter()
                        .map(|(message, level, start, end, line)| {
                            let level = match level {
                                1 => "argument",
                                2 => "load",
                                _ => "syntax",
                            };
                            Object::array(vec![
                                crate::vm::native_methods::pack_format::bytes_to_string(&message),
                                Object::symbol(level.to_string()),
                                Object::Int(start as i64),
                                Object::Int(end as i64),
                                Object::Int(line),
                            ])
                        })
                        .collect(),
                ))
            }
            "__prism_parse_success__" => {
                let source = string_bytes(arguments.first(), position)?;
                let options = string_bytes(arguments.get(1), position)?;
                let succeeded = unsafe {
                    pm_parse_success_p(source.as_ptr(), source.len(), options_pointer(&options))
                };
                Ok(Object::Bool(succeeded))
            }
            // `__prism_string_query__(kind, string, encoding_name)` answers 1
            // for true, 0 for false and -1 for an encoding Prism cannot read.
            "__prism_string_query__" => {
                let query = match arguments.first().view() {
                    Some(View::Symbol(kind)) => match kind.as_str().as_ref() {
                        "local" => pm_string_query_local,
                        "constant" => pm_string_query_constant,
                        _ => pm_string_query_method_name,
                    },
                    _ => pm_string_query_method_name,
                };
                let text = string_bytes(arguments.get(1), position)?;
                let encoding = string_bytes(arguments.get(2), position)?;
                let encoding = std::ffi::CString::new(encoding).unwrap_or_default();
                let answer = unsafe { query(text.as_ptr(), text.len(), encoding.as_ptr()) };
                Ok(Object::Int(i64::from(answer)))
            }
            _ => Ok(Object::Nil),
        }
    }
}

/// What MRI's parser is told about code it reads: where it starts, which
/// command-line switches wrap it, whether it is the main script, and the
/// locals of the scopes around it.
pub struct PrismReading<'a> {
    pub start_line: i32,
    pub command_line: &'a str,
    pub main_script: bool,
    pub partial_script: bool,
    pub scopes: Option<&'a [String]>,
    /// Whether the source is a whole file, which prism checks in mapped
    /// chunks it gives back when the check ends.
    pub whole_file: bool,
}

/// The names a method's bare `*`, `**`, and `&` parameters bind to, which
/// a `...` parameter binds all three of.
const ANONYMOUS_PARAMETERS: [&str; 3] = [
    crate::parser::ANONYMOUS_SPLAT,
    crate::parser::ANONYMOUS_KWREST,
    crate::parser::ANONYMOUS_BLOCK,
];

/// Prism's flags for the arguments a scope with these locals can hand on:
/// positionals, keywords, and the block for the anonymous parameters it
/// binds, and `...` when it binds all three.
fn scope_forwarding(names: &[String]) -> u8 {
    let flags = ANONYMOUS_PARAMETERS
        .iter()
        .zip([0x1, 0x2, 0x4])
        .filter(|(anonymous, _)| names.iter().any(|name| name == *anonymous))
        .fold(0u8, |flags, (_, flag)| flags | flag);
    if flags == 0x7 { flags | 0x8 } else { flags }
}

/// The options prism reads, laid out the way its Ruby library's
/// `dump_options` lays them out, for Ruby 4.0.
fn serialized_options(reading: &PrismReading) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(0u32.to_ne_bytes());
    bytes.extend(reading.start_line.to_ne_bytes());
    bytes.extend(0u32.to_ne_bytes());
    bytes.push(0);
    let switches = reading
        .command_line
        .chars()
        .fold(0u8, |value, switch| match switch {
            'a' => value | 0b000001,
            'e' => value | 0b000010,
            'l' => value | 0b000100,
            'n' => value | 0b001000,
            'p' => value | 0b010000,
            'x' => value | 0b100000,
            _ => value,
        });
    bytes.push(switches);
    // Ruby 4.0's grammar.
    bytes.push(3);
    bytes.push(0);
    bytes.push(u8::from(reading.main_script));
    bytes.push(u8::from(reading.partial_script));
    bytes.push(0);
    match reading.scopes {
        Some(names) => {
            let forwarding = scope_forwarding(names);
            let locals: Vec<&String> = names
                .iter()
                .filter(|name| !ANONYMOUS_PARAMETERS.contains(&name.as_str()))
                .collect();
            bytes.extend(1u32.to_ne_bytes());
            bytes.extend((locals.len() as u32).to_ne_bytes());
            bytes.push(forwarding);
            for name in locals {
                bytes.extend((name.len() as u32).to_ne_bytes());
                bytes.extend(name.as_bytes());
            }
        }
        None => bytes.extend(0u32.to_ne_bytes()),
    }
    bytes
}

/// Whether MRI's parser refuses `source` read as `reading` says.
pub fn prism_refuses(source: &str, reading: &PrismReading) -> bool {
    let options = serialized_options(reading);
    let bytes = crate::file_loader::escaped_source_bytes(source)
        .unwrap_or_else(|| source.as_bytes().to_vec());
    let parse = || {
        // SAFETY: the source and the options live for the call, which reads
        // them and keeps neither.
        unsafe { pm_parse_success_p(bytes.as_ptr(), bytes.len(), options_pointer(&options)) }
    };
    if reading.whole_file {
        !super::prism_arena::in_an_arena(parse)
    } else {
        !parse()
    }
}

impl VirtualMachine {
    /// Whether MRI's parser refuses the main script `source`, wrapped by the
    /// command-line switches `command_line` names, such as `n` for `-n`.
    pub fn prism_refuses_program(source: &str, command_line: &str) -> bool {
        prism_refuses(
            source,
            &PrismReading {
                start_line: 1,
                command_line,
                main_script: true,
                partial_script: false,
                scopes: None,
                whole_file: true,
            },
        )
    }

    /// The SyntaxError message MRI gives for a program it refuses, laid out
    /// over prism under `path`, or None when prism accepts it.
    pub fn program_syntax_message(
        &mut self,
        source: &str,
        path: &str,
        start_line: i64,
    ) -> Option<String> {
        let main = self.globals().get("__main__").unwrap_or(Object::Nil);
        let report = self
            .send_to_object(
                main,
                "__syntax_error_report__",
                vec![
                    Object::string(source.to_string()),
                    Object::string(path.to_string()),
                    Object::Int(start_line),
                    Object::array(Vec::new()),
                ],
                Position::default(),
            )
            .ok()?;
        let View::Array(pair) = report.view() else {
            return None;
        };
        let pair = pair.borrow().to_vec();
        match pair.as_slice() {
            [class, message]
                if let (View::String(class), View::String(message)) =
                    (class.view(), message.view())
                    && &*class.as_str() == "SyntaxError" =>
            {
                Some(message.as_str().to_string())
            }
            _ => None,
        }
    }
}

/// The bytes of prism's serialized parse result, read from the front.
struct SerializedReading<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl SerializedReading<'_> {
    fn byte(&mut self) -> Option<u8> {
        let held = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(held)
    }

    fn skip(&mut self, count: usize) -> Option<()> {
        (self.at + count <= self.bytes.len()).then(|| self.at += count)
    }

    fn varuint(&mut self) -> Option<usize> {
        let mut value = 0usize;
        let mut shift = 0;
        loop {
            let held = self.byte()?;
            value |= usize::from(held & 0x7f) << shift;
            if held < 0x80 {
                return Some(value);
            }
            shift += 7;
        }
    }

    fn varsint(&mut self) -> Option<i64> {
        let value = self.varuint()? as i64;
        Some((value >> 1) ^ -(value & 1))
    }

    fn location(&mut self) -> Option<usize> {
        let start = self.varuint()?;
        self.varuint()?;
        Some(start)
    }

    fn embedded_bytes(&mut self) -> Option<Vec<u8>> {
        let length = self.varuint()?;
        let text = self.bytes.get(self.at..self.at + length)?;
        self.at += length;
        Some(text.to_vec())
    }

    fn embedded_string(&mut self) -> Option<String> {
        Some(String::from_utf8_lossy(&self.embedded_bytes()?).into_owned())
    }
}

/// The warnings prism gives at its verbose level for `source`, each with the
/// line it is on, as MRI writes them when `$VERBOSE` is true. The serialized
/// result holds them ahead of the tree, which is not read.
pub fn prism_verbose_warnings(source: &str, main_script: Option<&str>) -> Vec<(usize, String)> {
    let options = serialized_options(&PrismReading {
        start_line: 1,
        command_line: main_script.unwrap_or(""),
        main_script: main_script.is_some(),
        partial_script: false,
        scopes: None,
        whole_file: true,
    });
    let bytes = crate::file_loader::escaped_source_bytes(source)
        .unwrap_or_else(|| source.as_bytes().to_vec());
    // The buffer grows in the arena, so its bytes are copied out before the
    // arena is unmapped.
    let serialized = super::prism_arena::in_an_arena(|| {
        let mut buffer = PrismBuffer::new();
        // SAFETY: the buffer was initialized by `PrismBuffer::new`, and the
        // source and options live for the call.
        unsafe {
            pm_serialize_parse(
                buffer.pointer(),
                bytes.as_ptr(),
                bytes.len(),
                options_pointer(&options),
            )
        };
        buffer.bytes()
    });
    verbose_warnings_in(&serialized).unwrap_or_default()
}

/// The line prism's result starts on and the offset each line starts at,
/// with the reading moved past the comments, magic comments, and the data
/// section to the errors.
fn diagnostics_in(reading: &mut SerializedReading) -> Option<(i64, Vec<usize>)> {
    // "PRISM", the version, and whether locations are left out.
    reading.skip(9)?;
    let encoding_length = reading.varuint()?;
    reading.skip(encoding_length)?;
    let start_line = reading.varsint()?;
    let line_starts: Vec<usize> = (0..reading.varuint()?)
        .map(|_| reading.varuint())
        .collect::<Option<_>>()?;
    for _ in 0..reading.varuint()? {
        reading.varuint()?;
        reading.location()?;
    }
    for _ in 0..reading.varuint()? {
        reading.location()?;
        reading.location()?;
    }
    if reading.byte()? != 0 {
        reading.location()?;
    }
    Some((start_line, line_starts))
}

/// One error prism found: its message, its level (0 for a syntax error, 1
/// for an argument error, 2 for a load error), the byte offsets it starts
/// and ends at, and the line it starts on.
type PrismError = (Vec<u8>, u8, usize, usize, i64);

/// The errors in a serialized parse result, or None for one that does not
/// read as prism lays them out.
fn errors_in(serialized: &[u8]) -> Option<Vec<PrismError>> {
    let mut reading = SerializedReading {
        bytes: serialized,
        at: 0,
    };
    let (start_line, line_starts) = diagnostics_in(&mut reading)?;
    (0..reading.varuint()?)
        .map(|_| {
            reading.varuint()?;
            let message = reading.embedded_bytes()?;
            let start = reading.varuint()?;
            let length = reading.varuint()?;
            let level = reading.byte()?;
            let line_index = line_starts.partition_point(|line_start| *line_start <= start);
            let line = start_line + line_index as i64 - 1;
            Some((message, level, start, start + length, line))
        })
        .collect()
}

/// The verbose warnings in a serialized parse result, or None for one that
/// does not read as prism lays them out.
fn verbose_warnings_in(serialized: &[u8]) -> Option<Vec<(usize, String)>> {
    let mut reading = SerializedReading {
        bytes: serialized,
        at: 0,
    };
    let (start_line, line_starts) = diagnostics_in(&mut reading)?;
    for _ in 0..reading.varuint()? {
        reading.varuint()?;
        reading.embedded_string()?;
        reading.location()?;
        reading.byte()?;
    }
    let mut warnings = Vec::new();
    for _ in 0..reading.varuint()? {
        reading.varuint()?;
        let message = reading.embedded_string()?;
        let start = reading.location()?;
        let verbose = reading.byte()? == 1;
        if verbose {
            let line_index = line_starts.partition_point(|line_start| *line_start <= start);
            let line = start_line + line_index as i64 - 1;
            warnings.push((line.max(1) as usize, message));
        }
    }
    Some(warnings)
}
