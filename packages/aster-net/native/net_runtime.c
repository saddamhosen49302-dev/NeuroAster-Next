#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <winsock2.h>
#include <ws2tcpip.h>
#pragma comment(lib, "ws2_32.lib")
typedef SOCKET aster_sock_t;
#define ASTER_INVALID_SOCK INVALID_SOCKET
#define ASTER_CLOSE_SOCK closesocket
static int g_wsa_inited = 0;
static void ensure_wsa(void) {
    if (!g_wsa_inited) {
        WSADATA wsa;
        if (WSAStartup(MAKEWORD(2, 2), &wsa) == 0) g_wsa_inited = 1;
    }
}
#else
#include <arpa/inet.h>
#include <netdb.h>
#include <sys/socket.h>
#include <unistd.h>
typedef int aster_sock_t;
#define ASTER_INVALID_SOCK (-1)
#define ASTER_CLOSE_SOCK close
static void ensure_wsa(void) {}
#endif

static char* dup_empty(void) {
    char* s = (char*)malloc(1);
    if (s) s[0] = '\0';
    return s;
}

int64_t aster_net_tcp_connect(const char* host, int64_t port) {
    if (!host || port <= 0 || port > 65535) return 0;
    ensure_wsa();

    struct addrinfo hints, *res = NULL, *rp = NULL;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;

    char port_str[16];
    int n = 0;
    int64_t p = port;
    char tmp[16];
    while (p > 0) { tmp[n++] = (char)('0' + (p % 10)); p /= 10; }
    for (int i = 0; i < n; i++) port_str[i] = tmp[n - 1 - i];
    port_str[n] = '\0';

    if (getaddrinfo(host, port_str, &hints, &res) != 0) return 0;

    aster_sock_t s = ASTER_INVALID_SOCK;
    for (rp = res; rp != NULL; rp = rp->ai_next) {
        s = socket(rp->ai_family, rp->ai_socktype, rp->ai_protocol);
        if (s == ASTER_INVALID_SOCK) continue;
        if (connect(s, rp->ai_addr, (int)rp->ai_addrlen) == 0) break;
        ASTER_CLOSE_SOCK(s);
        s = ASTER_INVALID_SOCK;
    }
    freeaddrinfo(res);
    if (s == ASTER_INVALID_SOCK) return 0;
    return (int64_t)(intptr_t)(s + 1);
}

int64_t aster_net_tcp_send(int64_t handle, const char* data) {
    if (handle <= 0 || !data) return -1;
    aster_sock_t s = (aster_sock_t)(handle - 1);
    int len = (int)strlen(data);
    int sent = send(s, data, len, 0);
    return (int64_t)sent;
}

char* aster_net_tcp_recv(int64_t handle, int64_t max_bytes) {
    if (handle <= 0 || max_bytes <= 0) return dup_empty();
    if (max_bytes > 65536) max_bytes = 65536;
    aster_sock_t s = (aster_sock_t)(handle - 1);
    char* buf = (char*)malloc((size_t)max_bytes + 1);
    if (!buf) return dup_empty();
    int r = recv(s, buf, (int)max_bytes, 0);
    if (r <= 0) {
        free(buf);
        return dup_empty();
    }
    buf[r] = '\0';
    return buf;
}

int64_t aster_net_tcp_close(int64_t handle) {
    if (handle <= 0) return -1;
    aster_sock_t s = (aster_sock_t)(handle - 1);
    ASTER_CLOSE_SOCK(s);
    return 0;
}