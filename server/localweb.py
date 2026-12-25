# -*- coding: utf-8 -*-
"""이 Mac 안에서만 듣는 웹 서버의 바탕 (bind-1222). plop 서버, 사용량 기록, Google 연결이 함께 쓴다.

파이썬의 HTTPServer 는 자리를 잡을 때 제 주소의 이름을 DNS 에 거꾸로 묻는다(socket.getfqdn). plop 은 그 이름을 쓰지 않는데,
DNS 가 답하지 않는 Mac 에서는 35초를 기다린 뒤에야 켜져서 설치 창이 "plop 이 켜지지 않았어요"로 끝났다. 그래서 묻지 않는다.
"""
import http.server
import socketserver
import sys


class Local(http.server.HTTPServer):
    def server_bind(self):
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address[:2]

    def handle_error(self, request, client_address):
        if not isinstance(sys.exc_info()[1], ConnectionError):   # 창을 닫거나 폰이 자리를 옮겨 끊긴 것은 늘 있는 일이라 적지 않는다(진짜 오류가 묻힌다)
            super().handle_error(request, client_address)


class Threaded(socketserver.ThreadingMixIn, Local):
    daemon_threads = True
