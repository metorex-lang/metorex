use super::run_example;

#[test]
fn test_signals_delivery_execution() {
    let expected = "true\ntrue\ntrue\nInterrupt\nshutting down\ntrue\nSIGTERM\ntrue\nDEFAULT\ntrue\n\nSIGTERM\n1\nhandled true\nunsupported signal 'SIGNOPE'\n";
    let output = run_example("signals/delivery.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_signals_delivery_parens_execution() {
    let expected = "true\ntrue\ntrue\nInterrupt\nshutting down\ntrue\nSIGTERM\ntrue\nDEFAULT\ntrue\n\nSIGTERM\n1\nhandled true\nunsupported signal 'SIGNOPE'\n";
    let output = run_example("signals/delivery_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_signals_exception_construction_execution() {
    let expected = "SIGINT\nSIGINT\ntrue\nSIGINT\nSIGINT\nSIGTERM\nSIGTERM\ncustom name\ncustom name\ntrue\ninvalid signal number 100000\ninvalid signal name NONEXISTENT\ninvalid signal name NONEXISTENT\nbad signal type Object\nwrong number of arguments (given 2, expected 1)\nstill a message\ntrue\n";
    let output = run_example("signals/exception_construction.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_signals_exception_construction_parens_execution() {
    let expected = "SIGINT\nSIGINT\ntrue\nSIGINT\nSIGINT\nSIGTERM\nSIGTERM\ncustom name\ncustom name\ntrue\ninvalid signal number 100000\ninvalid signal name NONEXISTENT\ninvalid signal name NONEXISTENT\nbad signal type Object\nwrong number of arguments (given 2, expected 1)\nstill a message\ntrue\n";
    let output = run_example("signals/exception_construction_parens.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_signals_signame_execution() {
    let expected = concat!(
        "EXIT\n",
        "TERM\n",
        "nil\n",
        "ABRT\n",
        "CHLD\n",
        "true\n",
        "EXIT\n",
        "no implicit conversion of String into Integer\n",
        "can't convert NotANumber to Integer (NotANumber#to_int gives String)\n"
    );
    let output = run_example("signals/signame.rb");
    assert_eq!(output, expected);
}

#[test]
fn test_signals_signame_parens_execution() {
    let expected = concat!(
        "EXIT\n",
        "TERM\n",
        "nil\n",
        "ABRT\n",
        "CHLD\n",
        "true\n",
        "EXIT\n",
        "no implicit conversion of String into Integer\n",
        "can't convert NotANumber to Integer (NotANumber#to_int gives String)\n"
    );
    let output = run_example("signals/signame_parens.rb");
    assert_eq!(output, expected);
}

/// The expected output of both `signals/streams_of_a_command` variants, which differ only in
/// whether the calls are written with parentheses.
const STREAMS_OF_A_COMMAND: &str = concat!(
    "\"to_the_output\\nto_the_error\\n\"\n",
    "0\n",
    "\"only_the_output\\n\"\n",
    "\"\"\ntrue\nnil\n"
);

#[test]
fn test_signals_streams_of_a_command_execution() {
    let output = run_example("signals/streams_of_a_command.rb");
    assert_eq!(output, STREAMS_OF_A_COMMAND);
}

#[test]
fn test_signals_streams_of_a_command_no_parens_execution() {
    let output = run_example("signals/streams_of_a_command_no_parens.rb");
    assert_eq!(output, STREAMS_OF_A_COMMAND);
}

/// The expected output of both `signals/what_answers_a_signal` variants, which differ only in
/// whether the calls are written with parentheses.
const WHAT_ANSWERS_A_SIGNAL: &str = concat!(
    "\"IGNORE\"\n",
    "answered true\n",
    "\"SYSTEM_DEFAULT\"\n",
    "true\n",
    "\"DEFAULT\"\n",
    "\"can't trap reserved signal: SIGSEGV\"\n",
    "\"invalid signal number (300)\"\n",
    "\"bad signal type NilClass\"\n",
    "on the way out\n",
    "at_exit\n"
);

#[test]
fn test_signals_what_answers_a_signal_execution() {
    let output = run_example("signals/what_answers_a_signal.rb");
    assert_eq!(output, WHAT_ANSWERS_A_SIGNAL);
}

#[test]
fn test_signals_what_answers_a_signal_no_parens_execution() {
    let output = run_example("signals/what_answers_a_signal_no_parens.rb");
    assert_eq!(output, WHAT_ANSWERS_A_SIGNAL);
}

/// The expected output of both `signals/trapped_from_outside` variants.
const TRAPPED_FROM_OUTSIDE_OUTPUT: &str = concat!("[15]\n", "1\n");

#[test]
fn test_signals_trapped_from_outside_execution() {
    let output = run_example("signals/trapped_from_outside.rb");
    assert_eq!(output, TRAPPED_FROM_OUTSIDE_OUTPUT);
}

#[test]
fn test_signals_trapped_from_outside_no_parens_execution() {
    let output = run_example("signals/trapped_from_outside_no_parens.rb");
    assert_eq!(output, TRAPPED_FROM_OUTSIDE_OUTPUT);
}

/// The expected output of both `signals/child_status` variants.
const CHILD_STATUS: &str = concat!(
    "[\"pid N exit 0\", \"#<Process::Status: pid N exit 0>\", true, 0, true, false, nil, false, nil, false]\n",
    "[\"pid N exit 3\", \"#<Process::Status: pid N exit 3>\", true, 3, false, false, nil, false, nil, false]\n",
    "3\n",
    "[\"pid N SIGKILL (signal KILL)\", \"#<Process::Status: pid N SIGKILL (signal KILL)>\", false, nil, nil, true, \"KILL\", false, nil, false]\n",
    "[\"pid N stopped SIGSTOP (signal STOP)\", \"#<Process::Status: pid N stopped SIGSTOP (signal STOP)>\", false, nil, nil, false, nil, true, \"STOP\", false]\n",
    "[\"pid N SIGTERM (signal TERM)\", \"#<Process::Status: pid N SIGTERM (signal TERM)>\", false, nil, nil, true, \"TERM\", false, nil, false]\n",
    "[:==, :coredump?, :exited?, :exitstatus, :inspect, :pid, :signaled?, :stopped?, :stopsig, :success?, :termsig, :to_i, :to_s]\n",
);

#[test]
fn test_signals_child_status_execution() {
    let output = run_example("signals/child_status.rb");
    assert_eq!(output, CHILD_STATUS);
}

#[test]
fn test_signals_child_status_no_parens_execution() {
    let output = run_example("signals/child_status_no_parens.rb");
    assert_eq!(output, CHILD_STATUS);
}

/// The expected output of both `signals/kill_from_thread` variants.
const KILL_FROM_THREAD_OUTPUT: &str = "true\n\"negative signal name: -HUP\"\n";

#[test]
fn test_signals_kill_from_thread_execution() {
    let output = run_example("signals/kill_from_thread.rb");
    assert_eq!(output, KILL_FROM_THREAD_OUTPUT);
}

#[test]
fn test_signals_kill_from_thread_no_parens_execution() {
    let output = run_example("signals/kill_from_thread_no_parens.rb");
    assert_eq!(output, KILL_FROM_THREAD_OUTPUT);
}

#[test]
fn test_interrupt_raises_in_the_main_thread_of_a_fork_and_of_the_process() {
    let output = run_example("signals/interrupt_raises_in_the_main_thread.rb");
    assert_eq!(
        output,
        "\"DEFAULT\"\n\"READY\\n\"\n\"interrupted Interrupt\\n\"\n0\ninterrupted\n\"\"\n2\n"
    );
}

#[test]
fn a_signal_exception_raised_from_a_trap_ends_the_process_by_that_signal() {
    let output = run_example("signals/signal_exception_raised_from_a_trap_ends_quietly.rb");
    assert_eq!(output, "[true, 15, \"\"]\n".repeat(5));
}

#[test]
fn trap_answers_default_for_the_signals_ruby_handles_itself() {
    let output = run_example("signals/trap_answers_the_handler_ruby_starts_with.rb");
    assert_eq!(
        output,
        concat!(
            "[\"USR1\", \"DEFAULT\", \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
            "[\"USR2\", \"DEFAULT\", \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
            "[\"INT\", \"DEFAULT\", \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
            "[\"TERM\", \"DEFAULT\", \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
            "[\"HUP\", \"DEFAULT\", \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
            "[\"QUIT\", \"DEFAULT\", \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
            "[\"PIPE\", nil, \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
            "[\"CHLD\", \"DEFAULT\", \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
            "[\"ALRM\", \"DEFAULT\", \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
            "[\"WINCH\", \"SYSTEM_DEFAULT\", \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
            "[\"TTIN\", \"SYSTEM_DEFAULT\", \"IGNORE\", \"SYSTEM_DEFAULT\"]\n",
        )
    );
}

#[test]
fn a_thread_locks_a_mutex_while_a_trap_handler_waits_for_it() {
    let output = run_example("signals/thread_locks_a_mutex_while_a_trap_handler_runs.rb");
    assert_eq!(output, ":locked\n\"can't be called from trap context\"\n");
}

#[test]
fn a_signal_from_another_process_runs_its_handler_on_the_main_thread() {
    let output =
        run_example("signals/handler_runs_on_the_main_thread_while_another_thread_works.rb");
    assert_eq!(output, "[:main, \"SIGTERM\", true]\n[]\n");
}

#[test]
fn a_handler_joining_the_thread_main_is_joining_leaves_main_its_answer() {
    let output = run_example("signals/handler_joins_the_thread_main_is_joining.rb");
    assert_eq!(output, "[:handler, :done]\n[:main, :done]\n");
}

#[test]
fn signal_list_names_iot_and_the_platforms_own_signals() {
    let output = run_example("signals/signal_list_aliases_and_platform_signals.rb");
    assert_eq!(output, "true\n\"ABRT\"\ntrue\n\"INFO\"\n");
}

#[test]
fn a_child_forked_from_a_thread_runs_its_trap_handlers() {
    let output = run_example("signals/trap_in_a_child_forked_from_a_thread.rb");
    assert_eq!(output, "\"ready\\n\"\n\"trapped\\n\"\n");
}

#[test]
fn term_stops_a_worker_forked_from_a_thread() {
    let output = run_example("signals/term_stops_a_worker_forked_from_a_thread.rb");
    assert_eq!(output, "\"ping\\n\"\n\"stopped\\n\"\ntrue\n");
}

#[test]
fn a_chld_trap_runs_while_the_main_thread_waits_on_a_read_beside_another_thread() {
    let output = run_example("signals/chld_trap_runs_in_a_forked_child_blocked_on_a_read.rb");
    assert_eq!(output, "reaped every child\ntrue\n");
}
