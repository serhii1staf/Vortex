# Third-party notices

Vortex incorporates or distributes the following third-party components:

## Chromium Embedded Framework (CEF)

- Project: https://github.com/chromiumembedded/cef
- License: BSD 3-Clause (see `CEF-LICENSE.txt` in the distributed folder when available).
- The Windows release pins CEF `158.0.7+g8900448+chromium-158.0.8127.108`.
- CEF and Chromium contain additional third-party components with their own licenses.
  The CEF distribution's license and credits files must be retained with the application.

## Runtime libraries

The application uses the Windows system libraries and the Microsoft Visual C++
redistributable components required by the CEF binary distribution. The installer
must be tested on a clean Windows 10/11 x64 machine before publication.

No analytics, advertising SDK, crash-report upload service, or remote telemetry is
included in Vortex. Game URLs and local profiles remain on the user's computer.
