# Deployment

Run `./deploy.sh` from a clean checkout. It syncs the working tree's build inputs, but tags the image with the current Git commit. Uncommitted source changes would make that tag misleading. Extra arguments go to `docker build` on `home`.

The SSH alias `home` and Docker context `home` must point to the same Docker host. The server needs Rust, Docker Compose, and the existing smart-home stack. The local Docker client needs GHCR push access.

`deploy.sh` builds with `cargo build --release --locked` on `home`, packages the binary with `Dockerfile.runtime`, and pushes the short commit tag followed by `latest` to GHCR. Compose uses the image already on the host (`--pull never`). The script then follows container logs. Stopping the log stream does not stop the container.

For rollback, pin the previous known-good GHCR commit tag in the smart-home Compose file, pull it, and recreate the service. Restore `latest` before the next normal deployment.
