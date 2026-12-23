// plop 실행기 (runtime-1222). plop.app/Contents/MacOS/plop
//
// macOS 는 손쉬운 사용·화면 기록·파일 접근을 프로그램마다 허락하고, 시스템 설정 목록에 그 프로그램의 이름을 적는다.
// 서버를 Python 으로 바로 돌리면 목록에 "Python" 이 뜨고, 거기서 켠 권한을 이 Mac 의 다른 Python 프로그램까지 함께 얻는다.
// 그래서 plop 이라는 이름과 서명을 가진 이 작은 프로그램이 묶음 안의 libpython 을 불러 서버를 돌린다.
//
// - 명령 줄은 python3 과 같다: plop -s server.py, plop -c "...", plop -m json.tool
//   서버가 도우미를 띄울 때 쓰는 sys.executable 도 이 프로그램이라, Apple 명령어 도구의 Python 이 없어도 된다.
// - launchd 가 바로 띄운 때(로그인하면 저절로 켜지는 자리)에는 옆 app 폴더의 파일만 돌린다. 다른 파일을 이 이름으로 등록해
//   plop 이 받은 권한을 빌려 쓰지 못하게 하고, 파이썬에 코드를 끼워 넣는 환경 변수도 읽지 않는다.
// 만들기: tools/runtime/build.py
#include <Python.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void up(char *path) {   // 한 칸 위 폴더
    char *slash = strrchr(path, '/');
    if (slash) *slash = 0;
}

static int safe_flag(const char *arg) {   // 키 보관소 도우미(tools/keyhelper/main.swift)의 SAFE_FLAGS 와 같게
    static const char *flags[] = {"-u", "-B", "-I", "-s", "-E", "-O", "-OO"};
    for (size_t i = 0; i < sizeof flags / sizeof *flags; i++)
        if (!strcmp(arg, flags[i])) return 1;
    return 0;
}

// 돌리려는 파일이 <plop.app 이 있는 폴더>/app/ 안에 있나
static int ours(const char *root, int argc, char **argv) {
    char want[PATH_MAX], real[PATH_MAX];
    int i = 1;
    while (i < argc && safe_flag(argv[i])) i++;
    if (i >= argc || !realpath(argv[i], real)) return 0;
    if (snprintf(want, sizeof want, "%s/app/", root) >= (int)sizeof want) return 0;
    return !strncmp(real, want, strlen(want));
}

int main(int argc, char **argv) {
    char raw[PATH_MAX], exe[PATH_MAX], home[PATH_MAX], root[PATH_MAX];
    uint32_t size = sizeof raw;
    if (_NSGetExecutablePath(raw, &size) || !realpath(raw, exe)) return 70;
    strlcpy(home, exe, sizeof home);
    up(home), up(home);                          // …/plop.app/Contents
    strlcpy(root, home, sizeof root);
    up(root), up(root);                          // plop.app 이 있는 폴더
    strlcat(home, "/Resources", sizeof home);    // 표준 라이브러리는 이 아래 lib/python3.x

    int login_item = getppid() == 1;
    if (login_item && !ours(root, argc, argv)) {
        fputs("plop: 이 자리에서는 plop 서버만 돌릴 수 있어요.\n", stderr);
        return 77;
    }

    PyPreConfig pre;
    PyPreConfig_InitPythonConfig(&pre);
    if (login_item) pre.use_environment = 0;
    PyStatus status = Py_PreInitializeFromBytesArgs(&pre, argc, argv);
    if (PyStatus_Exception(status)) Py_ExitStatusException(status);

    PyConfig config;
    PyConfig_InitPythonConfig(&config);
    if (login_item) config.use_environment = 0;
    status = PyConfig_SetBytesArgv(&config, argc, argv);
    if (!PyStatus_Exception(status)) status = PyConfig_SetBytesString(&config, &config.executable, exe);
    if (!PyStatus_Exception(status)) status = PyConfig_SetBytesString(&config, &config.home, home);
    if (!PyStatus_Exception(status)) status = Py_InitializeFromConfig(&config);
    PyConfig_Clear(&config);
    if (PyStatus_Exception(status)) Py_ExitStatusException(status);
    return Py_RunMain();
}
