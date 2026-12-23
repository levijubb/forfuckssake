ffs() {
  local _ffs_status=$?
  if [ $# -gt 0 ]; then
    command ffs "$@"
    return
  fi
  local _ffs_last _ffs_cmd
  _ffs_last=$(fc -ln -50 | sed 's/^[[:space:]]*//' | grep -vE '^ffs([[:space:]]|$)' | tail -n 1)
  _ffs_cmd=$(command ffs suggest "$_ffs_status" "$_ffs_last") || return
  history -s -- "$_ffs_cmd"
  eval "$_ffs_cmd"
}
