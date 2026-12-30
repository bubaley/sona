/* Integration receiver for an isolated, disposable Xvfb session. */
#include <gtk/gtk.h>
#include <gdk/gdkx.h>
#include <X11/keysym.h>
#include <string.h>

extern int XTestFakeKeyEvent(Display *, unsigned int, Bool, unsigned long);
static GtkWidget *entry;
static gboolean passed;

static gboolean toggle(gpointer arg) {
    Display *d = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    const KeySym standard[] = {XK_Control_L, XK_Alt_L, XK_space};
    const KeySym custom[] = {XK_Control_L, XK_Shift_L, XK_d};
    const KeySym *keys = g_getenv("SONA_TEST_CUSTOM") ? custom : standard;
    const int action = GPOINTER_TO_INT(arg);
    if (action >= 0)
        for (int i=0; i<3; ++i) XTestFakeKeyEvent(d,XKeysymToKeycode(d,keys[i]),True,25);
    if (action <= 0)
        for (int i=2; i>=0; --i) XTestFakeKeyEvent(d,XKeysymToKeycode(d,keys[i]),False,25);
    XFlush(d);
    return G_SOURCE_REMOVE;
}

static gboolean done(gpointer unused) {
    const char *text = gtk_entry_get_text(GTK_ENTRY(entry));
    passed = strstr(text,"завтра") != NULL;
    if (!passed && !unused) return G_SOURCE_CONTINUE;
    g_print("Test input received: %s\n",text);
    gtk_main_quit();
    return G_SOURCE_REMOVE;
}

int main(int argc, char **argv) {
    if (!g_getenv("SONA_ISOLATED_XVFB")) return 2;
    gtk_init(&argc,&argv);
    GtkWidget *window = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    entry = gtk_entry_new();
    gtk_container_add(GTK_CONTAINER(window),entry);
    gtk_widget_show_all(window);
    gtk_widget_grab_focus(entry);
    GdkWindow *w = gtk_widget_get_window(window);
    Display *d = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    XSetInputFocus(d,GDK_WINDOW_XID(w),RevertToParent,CurrentTime);
    XSync(d,False);
    const int hold = argc > 1 && strcmp(argv[1], "hold") == 0;
    g_timeout_add(600,toggle,GINT_TO_POINTER(hold));
    g_timeout_add(8300,toggle,GINT_TO_POINTER(-hold));
    g_timeout_add(100,done,NULL);
    g_timeout_add(30000,done,GINT_TO_POINTER(1));
    gtk_main();
    return passed ? 0 : 1;
}
