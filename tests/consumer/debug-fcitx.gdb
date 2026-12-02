set pagination off
set confirm off
set breakpoint pending on
break xcb_im_commit_string
commands
silent
printf "XIMTRACE server COMMIT %d bytes flags %d\n", $r8d, $edx
continue
end
break xcb_im_preedit_start_callback
commands
silent
printf "XIMTRACE server START\n"
continue
end
break xcb_im_preedit_done_callback
commands
silent
printf "XIMTRACE server DONE\n"
continue
end
break xcb_im_preedit_draw_callback
commands
silent
printf "XIMTRACE server DRAW\n"
continue
end
run
