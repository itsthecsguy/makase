/* What hyprctl does with one question. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>
int main(int n, char **a) {
  char q[4096] = "/", b[8192]; int batch = 0, j = 0;
  for (int i = 1; i < n; i++) if (!strcmp(a[i], "-j")) j = 1; else if (!strcmp(a[i], "--batch")) batch = 1;
  strcpy(q, batch ? "[[BATCH]]" : j ? "j/" : "/");
  for (int i = 1, first = 1; i < n; i++) { if (a[i][0] == '-') continue; if (!first) strcat(q, " "); strcat(q, a[i]); first = 0; }
  struct sockaddr_un u = {.sun_family = AF_UNIX}; snprintf(u.sun_path, sizeof u.sun_path, "%s/hypr/%s/.socket.sock", getenv("XDG_RUNTIME_DIR"), getenv("HYPRLAND_REAL") ? getenv("HYPRLAND_REAL") : getenv("HYPRLAND_INSTANCE_SIGNATURE"));
  int s = socket(AF_UNIX, SOCK_STREAM, 0); if (connect(s, (void *)&u, sizeof u)) { printf("Couldn't connect to %s. (4)\n", u.sun_path); return batch ? 0 : 4; }
  if (write(s, q, strlen(q)) < 0) return 5;
  ssize_t k; while ((k = read(s, b, sizeof b)) > 0) fwrite(b, 1, k, stdout);
  puts(""); return 0;
}
