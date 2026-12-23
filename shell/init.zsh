_ffs_preexec() { _ffs_pending=$1 }
_ffs_precmd() {
  local code=$?
  if [[ -n $_ffs_pending && $_ffs_pending != ffs && $_ffs_pending != ffs\ * ]]; then
    _ffs_last=$_ffs_pending
    _ffs_status=$code
  fi
  _ffs_pending=
}
typeset -ga preexec_functions precmd_functions
preexec_functions=(_ffs_preexec ${preexec_functions:#_ffs_preexec})
precmd_functions=(_ffs_precmd ${precmd_functions:#_ffs_precmd})

ffs() {
  if (( $# )); then
    command ffs "$@"
    return
  fi
  local _ffs_cmd
  _ffs_cmd=$(command ffs suggest "${_ffs_status:-0}" "$_ffs_last") || return
  print -rs -- "$_ffs_cmd"
  _ffs_last=$_ffs_cmd
  eval "$_ffs_cmd"
  _ffs_status=$?
  return $_ffs_status
}
