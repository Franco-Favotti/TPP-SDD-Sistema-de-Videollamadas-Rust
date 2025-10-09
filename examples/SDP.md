v=<version>
o=<username> <session-id> <session-version> IN IP4 <origin-ip>
s=<session-name>
t=<start-time> <stop-time>
m=<media> <port> <proto> <fmt>
c=IN IP4 <connection-address>
a=ice-ufrag:<ice-username-fragment>
a=ice-pwd:<ice-password>
a=candidate:<foundation> <component-id> <transport> <priority> <connection-address> <port> typ <type>

v=<version>
    - La versión del formato SDP.
    - Siempre 0 en las implementaciones actuales. Obligatorio por la sintaxis.

o=<username> <session-id> <session-version> IN IP4 <origin-ip>
    - username: identificador del autor de la sesión (puede ser - si no importa).
    - session-id: número único de la sesión.
    - session-version: versión de la sesión, se incrementa si se actualiza la SDP.
    - IN: indica que la red es Internet.
    - IP4: indica que usa IPv4.
    - origin-ip: dirección de origen.

s=<session-name>
    - Nombre de la sesión.
    - Obligatorio sintácticamente; puede estar vacío.

t=<start-time> <stop-time>
    - Indica el tiempo de validez de la sesión.
    - 0 0 significa que la sesión es permanente o sin límite de tiempo.

m=<media> <port> <proto> <fmt>
    - media: tipo de medio (audio, video, application, etc.).
    - port: puerto local (puede ser 9 como placeholder cuando se usa ICE).
    - proto: perfil del protocolo de transporte (ej: UDP/TLS/RTP/SAVPF, UDP/DTLS/SCTP).
    - fmt: identificador de formato de payload o "*" si no aplica.

c=IN IP4 <connection-address>
    - Dirección de conexión.
    - 0.0.0.0 indica que la IP real se definirá con los candidatos ICE.

a=ice-ufrag:<ice-username-fragment>
    - Fragmento de nombre de usuario para ICE.
    - Se usa en los STUN Binding Requests para autenticar la sesión.

a=ice-pwd:<ice-password>
    - Contraseña ICE, usada junto con ice-ufrag para autenticar mensajes STUN.

a=candidate:<foundation> <component-id> <transport> <priority> <connection-address> <port> typ <type>
 
    - foundation: identificador del grupo de candidatos (ayuda a optimizar checks).
    - component-id: 1=RTP, 2=RTCP (con rtcp-mux solo se usa 1).
    - transport: normalmente UDP.
    - priority: prioridad del candidato para la selección de pares ICE.
    - connection-address: IP del candidato.
    - port: puerto del candidato.
    - typ: tipo de candidato (host para IP local, srflx o relay si hubiera STUN/TURN).


-----------------------------------------------------------------------------------------------------------

Ejemplo completo:

v=0
o=- 1234567890 1234567890 IN IP4 127.0.0.1
s=ICE local
t=0 0
m=application 9 UDP/DTLS/SCTP webrtc-datachannel
c=IN IP4 0.0.0.0
a=ice-ufrag:abcd
a=ice-pwd:1234567890abcdef12345678
a=ice-options:ice2
a=fingerprint:sha-256 AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99
a=setup:actpass
a=mid:0
a=sctp-port:5000
a=candidate:1 1 UDP 2130706431 192.168.0.10 5000 typ host


Ejemplo Resumido UDP:

v=0
o=- 1234567890 1234567890 IN IP4 127.0.0.1
s=ICE local
t=0 0
m=application 9 UDP *
c=IN IP4 0.0.0.0
a=ice-ufrag:abcd
a=ice-pwd:1234567890abcdef12345678
a=ice-options:ice2
a=candidate:1 1 UDP 2130706431 192.168.0.10 5000 typ host