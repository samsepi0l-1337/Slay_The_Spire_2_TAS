"""Exercise both public fixture commands after dotnet build -c Release."""

import json
import socket
import subprocess
import threading
import unittest
from pathlib import Path

SERVER = ["dotnet", "bridge/Sts2TelemetryBridge/bin/Release/net8.0/Sts2TelemetryBridge.dll"]
FIXTURE = Path("data/fixtures/telemetry-combat.json")


class Fixture(unittest.TestCase):
    def test_smoke(self):
        for args in ([], ["bridge-smoke"]):
            result = subprocess.check_output(SERVER + args, timeout=15)
            self.assertEqual(json.loads(result), dict(
                schema_version=1, transport="fixture", fail_closed=True, frame="TelemetrySnapshot"
            ))
        for args in (["pipe-serve"], ["unknown"]):
            self.assertEqual(subprocess.run(SERVER + args, capture_output=True, timeout=15).returncode, 2)

    def test_pipe_serve(self):
        with socket.socket() as reservation:
            reservation.bind(("127.0.0.1", 0))
            address = reservation.getsockname()
        listen = f"127.0.0.1:{address[1]}"
        command = SERVER + ["pipe-serve", "--listen", listen, "--fixture", str(FIXTURE)]
        with subprocess.Popen(command, stdout=subprocess.PIPE) as server:
            watchdog = threading.Timer(20, server.kill)
            watchdog.start()
            try:
                self.assertEqual(json.loads(server.stdout.readline())["listen"], listen)
                with socket.create_connection(address, timeout=5) as client, client.makefile("rb") as frames:
                    payload = json.loads(FIXTURE.read_bytes())
                    for sequence in range(1, 4):
                        if sequence > 1:
                            client.sendall(b'{"action":{"action_type":"end_turn"}}\n')
                        self.assertEqual(json.loads(frames.readline()), dict(sequence=sequence, payload=payload))
                self.assertEqual(server.wait(timeout=5), 0)
            finally:
                watchdog.cancel()
                if server.poll() is None:
                    server.kill()


if __name__ == "__main__":
    unittest.main()
