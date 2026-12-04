# Experimental private-development binary RPM built from the tested CI executable.
%global debug_package %{nil}
Name:           trusttunnel-gui
Version:        0.2.15
Release:        1%{?dist}
Summary:        Native GTK4 desktop client for TrustTunnel
License:        Apache-2.0 AND MIT AND Unicode-3.0 AND (Apache-2.0 WITH LLVM-exception)
URL:            https://github.com/ilyakaverin/tt_client
Source0:        %{name}-%{version}.tar.gz
ExclusiveArch:  x86_64
BuildRequires:  desktop-file-utils
BuildRequires:  systemd-rpm-macros
Requires:       gtk4 >= 4.10
Requires:       rpm
Requires:       polkit
Requires:       /usr/bin/pkexec
Requires:       systemd
Requires:       /usr/bin/timeout
Requires:       /usr/bin/systemctl
Requires:       trusttunnel-core >= 1.3.0
%{?systemd_requires}

%description
Experimental native GTK4 interface for the official TrustTunnel VPN core.
The graphical application runs unprivileged. Configuration and credentials
are not included. The service is not started or enabled by installation.

%prep
%setup -q

%build
# The executable is compiled and tested by the Fedora CI job.

%install
install -D -m 0755 trusttunnel-gui %{buildroot}%{_bindir}/trusttunnel-gui
install -D -m 0755 trusttunnel-import-config %{buildroot}%{_libexecdir}/trusttunnel-import-config
install -D -m 0755 trusttunnel-list-profiles %{buildroot}%{_libexecdir}/trusttunnel-list-profiles
install -D -m 0644 packaging/polkit/io.github.ilyakaverin.TrustTunnelGui.policy \
    %{buildroot}%{_datadir}/polkit-1/actions/io.github.ilyakaverin.TrustTunnelGui.policy
install -D -m 0644 packaging/desktop/io.github.ilyakaverin.TrustTunnelGui.desktop \
    %{buildroot}%{_datadir}/applications/io.github.ilyakaverin.TrustTunnelGui.desktop
install -D -m 0644 packaging/desktop/io.github.ilyakaverin.TrustTunnelGui.svg \
    %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.ilyakaverin.TrustTunnelGui.svg
install -D -m 0644 packaging/systemd/trusttunnel.service \
    %{buildroot}%{_unitdir}/trusttunnel.service
install -D -m 0644 packaging/polkit/49-trusttunnel.rules \
    %{buildroot}%{_datadir}/polkit-1/rules.d/49-trusttunnel.rules
install -d -m 0700 %{buildroot}%{_sysconfdir}/trusttunnel/profiles
chmod 0700 %{buildroot}%{_sysconfdir}/trusttunnel

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/io.github.ilyakaverin.TrustTunnelGui.desktop
test "$(stat -c %a %{buildroot}%{_sysconfdir}/trusttunnel)" = 700
test ! -e %{buildroot}%{_sysconfdir}/trusttunnel/client.toml

# Deliberately omit systemd_post (preset) and any restart macro.
# Fedora's systemd file triggers reload the manager after unit changes.
%preun
# Final removal of the package-owned service may stop the VPN.
# Preserve a manually administered /etc unit instead.
if [ ! -e /etc/systemd/system/trusttunnel.service ] && \
   [ ! -L /etc/systemd/system/trusttunnel.service ]; then
    %systemd_preun trusttunnel.service
fi

%files
%license LICENSE THIRD_PARTY_LICENSES
%{_bindir}/trusttunnel-gui
%{_libexecdir}/trusttunnel-import-config
%{_libexecdir}/trusttunnel-list-profiles
%{_datadir}/polkit-1/actions/io.github.ilyakaverin.TrustTunnelGui.policy
%{_datadir}/applications/io.github.ilyakaverin.TrustTunnelGui.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.github.ilyakaverin.TrustTunnelGui.svg
%{_unitdir}/trusttunnel.service
%{_datadir}/polkit-1/rules.d/49-trusttunnel.rules
%dir %attr(0700,root,root) %{_sysconfdir}/trusttunnel
%dir %attr(0700,root,root) %{_sysconfdir}/trusttunnel/profiles
