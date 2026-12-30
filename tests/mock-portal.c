/* Isolated test bus only. Records Ctrl+V requests without sending input. */
#include <gio/gio.h>
#include <stdio.h>
#include <string.h>
#define BUS "org.freedesktop.portal.Desktop"
#define OBJ "/org/freedesktop/portal/desktop"
#define RD "org.freedesktop.portal.RemoteDesktop"
#define SVC "org.freedesktop.portal.GlobalShortcuts"
const char *xml = "<node><interface name='" SVC "'>"
"<property name='version' type='u' access='read'/>"
"<method name='CreateSession'><arg type='a{sv}' direction='in'/><arg type='o' direction='out'/></method>"
"<method name='BindShortcuts'><arg type='o' direction='in'/><arg type='a(sa{sv})' direction='in'/><arg type='s' direction='in'/><arg type='a{sv}' direction='in'/><arg type='o' direction='out'/></method>"
"</interface><interface name='" RD "'>"
"<property name='version' type='u' access='read'/>"
"<method name='CreateSession'><arg type='a{sv}' direction='in'/><arg type='o' direction='out'/></method>"
"<method name='SelectDevices'><arg type='o' direction='in'/><arg type='a{sv}' direction='in'/><arg type='o' direction='out'/></method>"
"<method name='Start'><arg type='o' direction='in'/><arg type='s' direction='in'/><arg type='a{sv}' direction='in'/><arg type='o' direction='out'/></method>"
"<method name='NotifyKeyboardKeycode'><arg type='o' direction='in'/><arg type='a{sv}' direction='in'/><arg type='i' direction='in'/><arg type='u' direction='in'/></method>"
"</interface><interface name='org.freedesktop.portal.Session'><method name='Close'/></interface></node>";
static GDBusNodeInfo *n;
static GDBusInterfaceVTable vt;
static GDBusConnection *bus;
static gchar *session;
static GVariant *version(GDBusConnection *c,const gchar *sender,const gchar *path,const gchar *iface,const gchar *name,GError **err,gpointer unused) {
    return g_variant_new_uint32(2);
}
static gboolean send(gpointer signal){
   g_print("Signal %s\n",(char*)signal);
   g_dbus_connection_emit_signal(bus,NULL,OBJ,SVC,signal,g_variant_new("(osta{sv})",session,"dictate",(guint64)1234,NULL),NULL);
   return FALSE;
}
static void call(GDBusConnection *c,const gchar *sender,const gchar *path,const gchar *iface,const gchar *name,GVariant *args,GDBusMethodInvocation *inv,gpointer unused){
  if(!strcmp(name,"Close")) {
      g_print("Call Close\n");
      g_dbus_method_invocation_return_value(inv,NULL);
      return;
  }
  if(!strcmp(name,"NotifyKeyboardKeycode")) {
      gint32 code; guint32 state;
      g_variant_get_child(args,2,"i",&code);
      g_variant_get_child(args,3,"u",&state);
      if (code==47 && state && g_getenv("WAYLAND_DISPLAY")) {
          char *text=NULL;
          g_assert(g_spawn_command_line_sync("wl-paste -n",&text,NULL,NULL,NULL));
          g_assert(text && strstr(text,"завтра"));
          g_free(text);
          g_print("Client read transcript\n");
      }
      g_print("Keyboard %d %u\n",code,state);
      g_dbus_method_invocation_return_value(inv,NULL);
      return;
  }
  gboolean create=!strcmp(name,"CreateSession");
  GVariant *options=g_variant_get_child_value(args,g_variant_n_children(args)-1);
  const char *token=NULL,*st=NULL;
  g_variant_lookup(options,"handle_token","&s",&token);
  char *client=g_strdelimit(g_strdup(sender+1),".",'_');
  char *request=g_strdup_printf(OBJ "/request/%s/%s",client,token);
  GVariantBuilder b;
  g_variant_builder_init(&b,G_VARIANT_TYPE_VARDICT);
  g_print("Call %s %s\n",name,g_variant_print(args,TRUE));
  if(create) {
    g_variant_lookup(options,"session_handle_token","&s",&st);
    gchar *handle=g_strdup_printf(OBJ "/session/%s/%s",client,st);
    g_variant_builder_add(&b,"{sv}","session_handle",g_variant_new_string(handle));
    if(!strcmp(iface,SVC))session=handle;
    else g_assert(g_dbus_connection_register_object(bus,handle,n->interfaces[2],&vt,NULL,NULL,NULL));
  } else if(!strcmp(name,"SelectDevices")){
    guint mode=0;
    g_assert(g_variant_lookup(options,"persist_mode","u",&mode) && mode==2);
    guint types=0;
    g_assert(g_variant_lookup(options,"types","u",&types) && types==1);
  } else if(!strcmp(name,"Start")){
    g_variant_builder_add(&b,"{sv}","restore_token",g_variant_new_string("test-keyboard-next"));
    g_variant_builder_add(&b,"{sv}","devices",g_variant_new_uint32(1));
  } else {
    GVariant *shortcuts=g_variant_parse(G_VARIANT_TYPE("a(sa{sv})"),"[('dictate',{'description': <'Test dictation'>,'trigger_description': <'Ctrl+Alt+Space'>})]",NULL,NULL,NULL);
    g_variant_builder_add(&b,"{sv}","shortcuts",shortcuts);
    g_timeout_add(12500,send,"Activated");
    g_timeout_add(13600,send,"Activated");
    g_timeout_add(15000,send,"Deactivated");
    g_timeout_add(15015,send,"Activated");
    g_timeout_add(21100,send,"Deactivated");
  }
  g_dbus_method_invocation_return_value(inv,g_variant_new("(o)",request));
  g_dbus_connection_emit_signal(bus,sender,request,"org.freedesktop.portal.Request","Response",g_variant_new("(ua{sv})",0,&b),NULL);
}
int main(){
  vt=(GDBusInterfaceVTable){call,version,NULL};
  bus=g_bus_get_sync(G_BUS_TYPE_SESSION,NULL,NULL);
  n=g_dbus_node_info_new_for_xml(xml,NULL);
  g_dbus_connection_register_object(bus,OBJ,n->interfaces[0],&vt,NULL,NULL,NULL);
  g_dbus_connection_register_object(bus,OBJ,n->interfaces[1],&vt,NULL,NULL,NULL);
  g_bus_own_name_on_connection(bus,BUS,0,NULL,NULL,NULL,NULL);
  g_main_loop_run(g_main_loop_new(NULL,FALSE));
}
