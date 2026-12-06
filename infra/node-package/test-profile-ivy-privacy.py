"""Profile proxy privacy contract; runs without binding network sockets."""
import io
import runpy
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

module = runpy.run_path(str(Path(__file__).with_name('public-profile-server')))
handler = next(value for value in module.values() if isinstance(value, type) and hasattr(value, 'serve_ivy_videos'))
globals_ = handler.serve_ivy_videos.__globals__

class IvyPrivacyTest(unittest.TestCase):
    def test_state_paths_follow_the_configured_identity(self):
        import os
        with patch.dict(os.environ, {"MACKSIE_STATE_DIR": "/tmp/profile-root", "MACKSIE_IDENTITY_FILE": "/tmp/direct-core-state/identity.json"}):
            loaded = runpy.run_path(str(Path(__file__).with_name('public-profile-server')))
        self.assertEqual(loaded['AUTH_TOKEN_PATH'], Path('/tmp/direct-core-state/auth-token'))
        self.assertEqual(loaded['CHRONICLE_PATH'], Path('/tmp/direct-core-state/chronicle.json'))

    def test_metadata_only_uses_public_core_routes(self):
        results = []
        fake = SimpleNamespace(_send_json=lambda status, data: results.append((status, data)))
        with patch.dict(globals_, proxy_keep_request=lambda path: (True, {'path': path})):
            handler.serve_ivy_videos(fake)
            handler.serve_ivy_video_detail(fake, 'video')
        self.assertEqual(results[0][1]['path'], '/api/v1/ivy/public/videos')
        self.assertEqual(results[1][1]['path'], '/api/v1/ivy/public/videos/video')

    def test_stream_uses_public_route_without_public_caching(self):
        paths, headers = [], {}
        def stream(path):
            paths.append(path)
            return True, 'video/mp4', b'public bytes'
        fake = SimpleNamespace(send_response=lambda status: None, send_header=headers.__setitem__, end_headers=lambda: None, wfile=io.BytesIO())
        with patch.dict(globals_, proxy_keep_stream=stream):
            handler.serve_ivy_video_stream(fake, 'video')
        self.assertEqual(paths, ['/api/v1/ivy/public/videos/video/stream'])
        self.assertIn('no-store', headers['Cache-Control'])
        self.assertNotIn('Accept-Ranges', headers)
        self.assertEqual(fake.wfile.getvalue(), b'public bytes')

    def test_private_or_failed_stream_does_not_fallback_to_owner(self):
        responses = []
        fake = SimpleNamespace(_send_json=lambda status, data: responses.append(status))
        with patch.dict(globals_, proxy_keep_stream=lambda path: (False, None, b'')):
            handler.serve_ivy_video_stream(fake, 'private')
        self.assertEqual(responses, [404])

if __name__ == '__main__':
    unittest.main()
