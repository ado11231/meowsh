if [[ $- == *i* && -t 0 && -t 1 && -z ${SSH_CONNECTION-} ]] &&
   [[ -z ${TMUX-} || -z ${MEOWSH_TTY-} ]] &&
   [[ ${MEOWSH_TTY-} != "$(/usr/bin/tty 2>/dev/null)" ]]; then
    if [[ ${TERM_PROGRAM-} == WarpTerminal ]]; then
        printf '%s\n' 'meowsh: the cat stays out of Warp so the shell can start' >&2
    elif [[ -o login ]]; then
        exec @MEOWSH_EXECUTABLE@ start --shell "${commands[zsh]:-/bin/zsh}" --login
    else
        exec @MEOWSH_EXECUTABLE@ start --shell "${commands[zsh]:-/bin/zsh}"
    fi
fi

# Inside Meowsh's own shell, mark each command as it starts with its first word only, and
# each prompt with the last command's exit status, so the cat can react to them. An empty
# line does not count as a command.
if [[ $- == *i* && ${MEOWSH_TTY-} == "$(/usr/bin/tty 2>/dev/null)" ]]; then
    _meowsh_ran=
    _meowsh_preexec() {
        local meowsh_words=(${(z)1})
        local meowsh_word=${meowsh_words[1]//[[:cntrl:]]/}
        printf '\033]@MEOWSH_COMMAND_MARK@;%s\007' "$meowsh_word"
        _meowsh_ran=1
    }
    _meowsh_precmd() {
        local meowsh_status=$?
        [[ -n $_meowsh_ran ]] && printf '\033]@MEOWSH_PROMPT_MARK@;%s\007' "$meowsh_status"
        _meowsh_ran=
        return $meowsh_status
    }
    # First in line, so other prompt hooks cannot change $? before it is read.
    preexec_functions=(_meowsh_preexec $preexec_functions)
    precmd_functions=(_meowsh_precmd $precmd_functions)
fi
