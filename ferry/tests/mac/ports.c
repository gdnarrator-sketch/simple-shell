// Two programs talk over Mach ports: one hands the other the end that listens, and hears when it has gone.
#include <stdio.h>
#include <string.h>
typedef int pid_t; int posix_spawn(pid_t *, const char *, void *, void *, char **, char **); int getpid(void);
typedef unsigned u; typedef struct { u bits, size, remote, local, voucher; int id; } H; typedef struct { H h; u n; u name, pad; unsigned short p2; unsigned char how, kind; u nd[2]; char text[32]; char tail[68]; } M;
extern u mach_task_self_, bootstrap_port; int mach_msg(H *, int, u, u, u, u, u), mach_port_allocate(u, u, u *), mach_port_insert_right(u, u, u, u), mach_port_extract_right(u, u, u, u *, u *), mach_port_mod_refs(u, u, u, int), mach_port_request_notification(u, u, int, u, u, u, u *), bootstrap_check_in(u, const char *, u *), bootstrap_look_up(u, const char *, u *), mach_port_insert_member(u, u, u); int kqueue(void); struct ev { unsigned long id; short what; unsigned short flags; u more; long data; void *own; }; int kevent(int, struct ev *, int, struct ev *, int, void *);
#define ok(x) do { printf("%s %s\n", (x) ? "ok  " : "FAIL", #x); fflush(stdout); } while (0)
int main(int c, char **v) { u me = mach_task_self_; M m;
    if (c > 2) { // the other program: says hello at the service and gets the listening end
        u s = 0, mine = 0, a, k; ok(bootstrap_look_up(bootstrap_port, v[2], &s) == 0); mach_port_allocate(me, 1, &mine); memset(&m, 0, sizeof m); m.h.bits = 0x80000000 | 19; m.h.remote = s; m.h.id = 7; m.h.size = 24 + 4 + 12 + 40; m.n = 1; m.name = mine; m.how = 20; strcpy(m.text, "hello from the child"); ok(mach_msg(&m.h, 1, m.h.size, 0, 0, 0, 0) == 0);
        ok(mach_msg(&m.h, 2 | 0x100, 0, sizeof m, mine, 5000, 0) == 0 && m.h.id == 8 && m.how == 16); u ear = m.name; for (int i = 0; i < 2; i++) { ok(mach_msg(&m.h, 2 | 0x100, 0, sizeof m, ear, 5000, 0) == 0 && m.h.id == 20 + i); }
        u before; mach_port_allocate(me, 1, &a); mach_port_request_notification(me, ear, 70, 0, a, 21, &before); ok(mach_msg(&m.h, 2 | 0x100, 0, sizeof m, a, 8000, 0) == 0 && m.h.id == 70); return 0; }
    u r = 0, s = 0, t = 0; ok(mach_port_allocate(me, 1, &r) == 0); ok(mach_port_extract_right(me, r, 20, &s, &t) == 0 && s == r && t == 17);
    memset(&m, 0, sizeof m); m.h.bits = 19; m.h.remote = s; m.h.size = 28; m.h.id = 3; ok(mach_msg(&m.h, 1, 28, 0, 0, 0, 0) == 0); ok(mach_msg(&m.h, 2, 0, sizeof m, r, 0, 0) == 0 && m.h.id == 3 && m.h.local == r); ok(mach_msg(&m.h, 2 | 0x100, 0, sizeof m, r, 50, 0) == 0x10004003);
    char name[64]; sprintf(name, "org.simpleos.test.%d", getpid()); u service = 0; ok(bootstrap_check_in(bootstrap_port, name, &service) == 0); u none; ok(bootstrap_look_up(bootstrap_port, "org.simpleos.nobody", &none) == 1102);
    char *a[] = { v[0], "child", name, 0 }; extern char **environ; pid_t p; ok(posix_spawn(&p, v[0], 0, 0, a, environ) == 0);
    int kq = kqueue(); struct ev e = { service, -8, 1, 0, 0, 0 }, got; ok(kevent(kq, &e, 1, &got, 1, 0) == 1 && got.what == -8); memset(&m, 0, sizeof m); ok(mach_msg(&m.h, 2 | 3 << 24, 0, sizeof m, service, 0, 0) == 0 && m.h.id == 7 && !strcmp(m.text, "hello from the child")); u child = m.name;
    memset(&m, 0, sizeof m); m.h.bits = 0x80000000 | 19; m.h.remote = child; m.h.id = 8; m.h.size = 24 + 4 + 12; m.n = 1; m.name = r; m.how = 16; ok(mach_msg(&m.h, 1, m.h.size, 0, 0, 0, 0) == 0);
    for (int i = 0; i < 2; i++) { memset(&m, 0, sizeof m); m.h.bits = 19; m.h.remote = s; m.h.size = 28; m.h.id = 20 + i; ok(mach_msg(&m.h, 1, 28, 0, 0, 0, 0) == 0); } return 0; }
