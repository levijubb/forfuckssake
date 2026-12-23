function _ffs_postexec --on-event fish_postexec
    set -l code $status
    if test -n "$argv[1]"; and not string match -qr '^ffs(\s|$)' -- $argv[1]
        set -g _ffs_last $argv[1]
        set -g _ffs_status $code
    end
end

function ffs
    if test (count $argv) -gt 0
        command ffs $argv
        return
    end
    set -q _ffs_status; or set -g _ffs_status 0
    set -l cmd (command ffs suggest $_ffs_status "$_ffs_last"); or return
    set -g _ffs_last $cmd
    eval $cmd
    set -g _ffs_status $status
    return $_ffs_status
end
