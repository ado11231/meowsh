if [[ $- == *i* && -t 0 && -t 1 && -z ${SSH_CONNECTION-} ]] &&
   [[ -z ${TMUX-} || -z ${MEOWSH_TTY-} ]] &&
   [[ ${MEOWSH_TTY-} != "$(/usr/bin/tty 2>/dev/null)" ]]; then
    if [[ ${TERM_PROGRAM-} == WarpTerminal ]]; then
        printf '%s\n' 'meowsh: the cat stays out of Warp so the shell can start' >&2
    elif shopt -q login_shell; then
        exec @MEOWSH_EXECUTABLE@ start --shell "$BASH" --login
    else
        exec @MEOWSH_EXECUTABLE@ start --shell "$BASH"
    fi
fi

# Inside Meowsh's own shell, mark each command as it starts with its first word only, and
# each prompt with the last command's exit status, so the cat can react to them. An empty
# line adds nothing to the history, so it does not count as a command.
if [[ $- == *i* && ${MEOWSH_TTY-} == "$(/usr/bin/tty 2>/dev/null)" ]]; then
    _meowsh_mark() {
        local meowsh_status=$? meowsh_latest
        meowsh_latest=$(HISTTIMEFORMAT= history 1)
        # The first prompt only notes the history, which is loaded after this file runs.
        if [[ -n ${_meowsh_started-} && $meowsh_latest != "$_meowsh_last" ]]; then
            printf '\033]@MEOWSH_PROMPT_MARK@;%s\007' "$meowsh_status"
        fi
        _meowsh_started=1
        _meowsh_last=$meowsh_latest
        return $meowsh_status
    }
    # bash 3.2, the one macOS ships, has no hook for a starting command, so a DEBUG trap
    # stands in. It runs before every command, so it only marks the first one after the
    # prompt is ready, and never the prompt's own commands. A trap already set is kept.
    _meowsh_ready=
    _meowsh_command_mark() {
        if [[ $BASH_COMMAND == _meowsh_mark ]]; then
            _meowsh_ready=
        elif [[ -n $_meowsh_ready ]]; then
            _meowsh_ready=
            local meowsh_word=${BASH_COMMAND%%[[:space:]]*}
            printf '\033]@MEOWSH_COMMAND_MARK@;%s\007' "${meowsh_word//[[:cntrl:]]/}"
        fi
    }
    PROMPT_COMMAND="_meowsh_mark${PROMPT_COMMAND:+;$PROMPT_COMMAND}"
    if [[ -z $(trap -p DEBUG) ]]; then
        PROMPT_COMMAND="$PROMPT_COMMAND;_meowsh_ready=1"
        trap _meowsh_command_mark DEBUG
    fi
fi
