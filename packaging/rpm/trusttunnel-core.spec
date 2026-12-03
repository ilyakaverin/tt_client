# Local experimental repackaging of an official, signed upstream binary.
# Set core_version explicitly to the reviewed upstream stable version.
%{!?core_version:%global core_version 1.3.0}
%global debug_package %{nil}
# Preserve publisher-signed executable bytes; this is not a Fedora distro submission.
%global __os_install_post %{nil}

Name:           trusttunnel-core
Version:        %{core_version}
Release:        1%{?dist}
Summary:        TrustTunnel command-line VPN core
License:        Apache-2.0
URL:            https://github.com/TrustTunnel/TrustTunnelClient
Source0:        trusttunnel-core-%{version}-%{_arch}.tar.gz
Source1:        trusttunnel-release-key.gpg
ExclusiveArch:  x86_64 aarch64
BuildRequires:  gnupg2
BuildRequires:  binutils
BuildRequires:  coreutils

%description
Experimental repackaging of the official TrustTunnel CLI binary.
Independent of the GTK desktop application. No credentials or configuration
are shipped, and no service is started or enabled by this package.

%prep
%setup -q -n trusttunnel-core-%{version}-%{_arch}

%build
# Accept only a reviewed release key with the documented primary fingerprint.
export GNUPGHOME="$(mktemp -d)"
trap 'rm -rf "$GNUPGHOME"' EXIT
gpg --batch --import "%{SOURCE1}"
fingerprints="$(gpg --batch --with-colons --list-keys | awk -F: '$1 == "pub" { primary=1; next } primary && $1 == "fpr" { print $10; primary=0 }')"
test "$fingerprints" = "28645AC9776EC4C00BCE2AFC0FE641E7235E2EC6"
gpg --batch --verify trusttunnel_client.sig trusttunnel_client
case "%{_arch}" in
    x86_64) LC_ALL=C readelf -h trusttunnel_client | grep -q 'Advanced Micro Devices X86-64' ;;
    aarch64) LC_ALL=C readelf -h trusttunnel_client | grep -q 'AArch64' ;;
    *) exit 1 ;;
esac

%install
install -D -m 0755 trusttunnel_client %{buildroot}%{_libexecdir}/trusttunnel/trusttunnel_client
install -D -m 0644 trusttunnel_client.sig %{buildroot}%{_datadir}/trusttunnel-core/trusttunnel_client.sig

%check
cmp trusttunnel_client %{buildroot}%{_libexecdir}/trusttunnel/trusttunnel_client

%files
%license LICENSE
%doc PROVENANCE
%dir %{_libexecdir}/trusttunnel
%{_libexecdir}/trusttunnel/trusttunnel_client
%dir %{_datadir}/trusttunnel-core
%{_datadir}/trusttunnel-core/trusttunnel_client.sig
