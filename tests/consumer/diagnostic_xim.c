#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <xcb-imdkit/imdkit.h>

static xcb_connection_t *connection;
static void *original(const char *name) {
    void *library = dlopen("libxcb-imdkit.so.1", RTLD_NOW);
    void *function = library ? dlsym(library, name) : NULL;
    if (!function) abort();
    return function;
}
xcb_im_t *xcb_im_create(xcb_connection_t *conn, int screen, xcb_window_t win,
    const char *name, const char *locale, const xcb_im_styles_t *styles,
    const xcb_im_trigger_keys_t *on, const xcb_im_trigger_keys_t *off,
    const xcb_im_encodings_t *enc, uint32_t mask, xcb_im_callback cb, void *userdata) {
    connection = conn;
    return ((__typeof__(&xcb_im_create))original(__func__))(conn,screen,win,name,locale,styles,on,off,enc,mask,cb,userdata);
}
void xcb_im_commit_string(xcb_im_t *im, xcb_im_input_context_t *ic, uint32_t flag, const char *str, uint32_t length, uint32_t keysym) {
    ((__typeof__(&xcb_im_commit_string))original(__func__))(im,ic,flag,str,length,keysym);
    const char *delay = getenv("XIM_TEST_GAP_US");
    fprintf(stderr, "PROTOCOL commit length=%u gap=%s\n", length, delay);
    xcb_flush(connection);
    usleep(atoi(delay));
}
void xcb_im_preedit_done_callback(xcb_im_t *im, xcb_im_input_context_t *ic) {
    fprintf(stderr, "PROTOCOL preedit done\n");
    ((__typeof__(&xcb_im_preedit_done_callback))original(__func__))(im,ic);
}
