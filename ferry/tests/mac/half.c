#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <string.h>
#include <getopt.h>
#include <sys/wait.h>
#include <sys/socket.h>
static int bad; static void ok(const char*n,int c){printf("%s %s\n",c?"ok ":"BAD",n);bad+=!c;}
static pid_t deep(int k,int*v){ char pad[200]; memset(pad,k,200); if(k) return deep(k-1,v)+(pad[5]-k); *v=7; pid_t p=fork(); if(!p) *v=9; return p; }
int main(int c,char**v){
  if(c>1&&!strcmp(v[1],"kid")){ char b[9]={0}; int n=read(0,b,8); printf("kid got %s",b); return n; }
  int f[2],g[2]; pipe(f);
  int x=1; pid_t p=fork();
  if(!p){ x=2; dup2(f[1],1); close(f[0]); close(f[1]); printf("hello from the half %d",x); _exit(5); }
  int st=0; ok("waits for it",waitpid(p,&st,0)==p); ok("its number",WIFEXITED(st)&&WEXITSTATUS(st)==5); ok("the stack is back",x==1);
  close(f[1]); char b[64]={0}; read(f[0],b,63); ok("what it wrote",!strcmp(b,"hello from the half 2"));
  int q=0; p=deep(5,&q); if(!p) _exit(q); waitpid(p,&st,0); ok("from deep down",WEXITSTATUS(st)==9&&q==7);
  pipe(f); pipe(g); p=fork();
  if(!p){ dup2(f[0],0); dup2(g[1],1); close(f[1]); close(g[0]); execl(v[0],v[0],"kid",NULL); _exit(99); }
  close(f[0]); close(g[1]); write(f[1],"12345678",8); close(f[1]); memset(b,0,64); int n=0,k; while((k=read(g[0],b+n,60-n))>0) n+=k; waitpid(p,&st,0);
  ok("becomes another program",WEXITSTATUS(st)==8&&!strcmp(b,"kid got 12345678"));
  int s[2]; ok("socketpair",!socketpair(AF_UNIX,SOCK_STREAM,0,s)); write(s[0],"ab",2); memset(b,0,64); read(s[1],b,9); write(s[1],"c",1); read(s[0],b+2,1); ok("both ways",!strcmp(b,"abc"));
  char*a[]={"x","-a","file","-bval","--long=3","--nee","arg","--","rest",0}; static struct option l[]={{"long",2,0,'L'},{"need",1,0,'N'},{0}}; char got[99]=""; int o;
  while((o=getopt_long(9,a,"ab:",l,0))!=-1) sprintf(got+strlen(got),"%c%s ",o,optarg?optarg:"");
  ok("options",!strcmp(got,"a bval L3 Narg ")&&!strcmp(a[optind],"file")); printf("%s| %s %s\n",got,a[optind],a[optind+1]?a[optind+1]:"-");
  return bad;
}
