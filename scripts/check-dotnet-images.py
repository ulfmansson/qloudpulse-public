#!/usr/bin/env python3
"""Tries runtimeHint's .NET image names on names of real images, in the patterns a render of the chart holds.

  scripts/check-dotnet-images.py <file>         the file is what `helm template` wrote, with runtimeHint on
  scripts/check-dotnet-images.py --names        prints every name below, and what it has to be marked as

As scripts/check-java-images.py is for Java, whose patterns and names this reads too: an image that says both is Java,
and every name that script marks has to stay Java. WRONG_BUT_KNOWN are the ones the list gets wrong and is left to. A
change to the list that puts one of them right, or gets another name wrong, fails here, so the lists stay true.

A program is on the chart's list only if its own source or docs say that it runs on .NET. PROGRAMS says where that was
read, on 2026-12-25. The paths are on github.com unless they say otherwise. Microsoft's names under dotnet/ are those
its registry listed that day (https://mcr.microsoft.com/v2/_catalog).

Left out on purpose:
  - datalust/seq: its docs do not say what it runs on.
  - ghcr.io/actions/actions-runner: the runner is .NET, but what its container uses is the jobs it runs.
  - mcr.microsoft.com/azure-functions/node, python, java and powershell: the host is .NET, the function is not.
  - mcr.microsoft.com/powershell: Microsoft no longer maintains it.

Needs python3. The patterns are RE2 in the Collector, and use nothing that Python reads differently.
"""
import importlib.util
import os
import re
import sys

MICROSOFTS = """
mcr.microsoft.com/dotnet/aspnet mcr.microsoft.com/dotnet/runtime mcr.microsoft.com/dotnet/runtime-deps
mcr.microsoft.com/dotnet/sdk mcr.microsoft.com/dotnet/samples mcr.microsoft.com/dotnet/monitor
mcr.microsoft.com/dotnet/monitor/base mcr.microsoft.com/dotnet/aspire-dashboard mcr.microsoft.com/dotnet/core/aspnet
mcr.microsoft.com/dotnet/nightly/aspnet mcr.microsoft.com/dotnet/nightly/yarp
mcr.microsoft.com/dotnet/nightly/reverse-proxy mcr.microsoft.com/dotnet/framework/aspnet
mcr.microsoft.com/dotnet/framework/runtime mcr.microsoft.com/aspire/dashboard mcr.microsoft.com/aspire/nightly/dashboard
""".split()

# A registry that keeps copies, or fetches through, keeps the folder and the name.
MIRRORED = """
registry.example.com/dotnet/aspnet registry.example.com:5000/dotnet/runtime registry.example.com/mirror/dotnet/sdk
registry.example.com/mcr.microsoft.com/dotnet/aspnet registry.example.com/mcr/dotnet/runtime-deps
registry.example.com/mcr/dotnet/nightly/aspnet registry.example.com/mcr/dotnet/monitor/base
registry.example.com/mcr/dotnet/framework/wcf registry.example.com/mcr/dotnet/samples dotnet/aspnet
111122223333.dkr.ecr.eu-north-1.amazonaws.com/mcr/dotnet/aspnet
""".split()

# The runtime's own name in the last part: other vendors' images of it, and a company's own that say so.
NAMED = """
cgr.dev/chainguard/dotnet-runtime cgr.dev/chainguard/aspnet-runtime ubuntu/dotnet-aspnet ubuntu/dotnet-runtime
bitnami/dotnet bitnami/aspnet-core registry.access.redhat.com/ubi8/dotnet-80-runtime public.ecr.aws/lambda/dotnet
microsoft/dotnet microsoft/aspnetcore mcr.microsoft.com/azure-functions/dotnet
mcr.microsoft.com/azure-functions/dotnet-isolated mcr.microsoft.com/appsvc/dotnetcore
registry.example.com/shop/orders-dotnet registry.example.com/platform/base_dotnet8 registry.example.com/shop/aspnet
registry.example.com/mirror/dotnet-aspnet registry.example.com/shop/kafka-dotnet
""".split()

PROGRAMS = {
    "bagetter/bagetter": "bagetter/BaGetter: Dockerfile is on dotnet/aspnet",
    "btcpayserver/btcpayserver": "btcpayserver/btcpayserver: Dockerfile is on dotnet/aspnet",
    "ghcr.io/bitwarden/admin": "bitwarden/server: src/Admin/Dockerfile is on dotnet/aspnet",
    "ghcr.io/bitwarden/api": "bitwarden/server: src/Api/Dockerfile is on dotnet/aspnet",
    "ghcr.io/bitwarden/attachments": "bitwarden/server: util/Attachments/Dockerfile is on dotnet/aspnet",
    "ghcr.io/bitwarden/events": "bitwarden/server: src/Events/Dockerfile is on dotnet/aspnet",
    "ghcr.io/bitwarden/icons": "bitwarden/server: src/Icons/Dockerfile is on dotnet/aspnet",
    "ghcr.io/bitwarden/identity": "bitwarden/server: src/Identity/Dockerfile is on dotnet/aspnet",
    "ghcr.io/bitwarden/notifications": "bitwarden/server: src/Notifications/Dockerfile is on dotnet/aspnet",
    "ghcr.io/bitwarden/scim": "bitwarden/server: bitwarden_license/src/Scim/Dockerfile is on dotnet/aspnet",
    "ghcr.io/bitwarden/sso": "bitwarden/server: bitwarden_license/src/Sso/Dockerfile is on dotnet/aspnet",
    "mcr.microsoft.com/azure-databases/data-api-builder": "Azure/data-api-builder: Dockerfile is on dotnet/aspnet",
    "duplicati/duplicati": "duplicati/duplicati: Executables/Duplicati.Server/Duplicati.Server.csproj, net10.0",
    "eventstore/eventstore": "kurrent-io/KurrentDB, as it was called before: README.md, on the .NET Core runtime",
    "ghcr.io/microsoft/garnet": "microsoft/garnet: Dockerfile is on dotnet/runtime",
    "linuxserver/jackett": "Jackett/Jackett: src/Jackett.Server/Jackett.Server.csproj, net10.0",
    "jellyfin/jellyfin": "jellyfin/jellyfin: Jellyfin.Server/Jellyfin.Server.csproj, net11.0",
    "jvmilazz0/kavita": "Kareadita/Kavita: Kavita.Server/Kavita.Server.csproj, net10.0",
    "kurrentplatform/kurrentdb": "kurrent-io/KurrentDB: README.md, on the .NET Core runtime",
    "lscr.io/linuxserver/lidarr": "Lidarr/Lidarr: src/NzbDrone.Host/Lidarr.Host.csproj, net10.0",
    "nethermind/nethermind": "NethermindEth/nethermind: Dockerfile is on dotnet/aspnet",
    "nopcommerceteam/nopcommerce": "nopSolutions/nopCommerce: Dockerfile is on dotnet/aspnet",
    "octopusdeploy/octopusdeploy": "octopus.com/docs/installation/requirements: Octopus Server is a .NET application",
    "octopusdeploy/tentacle": "OctopusDeploy/OctopusTentacle: README.md, built for net10.0",
    "octopusdeploy/kubernetes-agent-tentacle":
        "OctopusDeploy/OctopusTentacle: docker/kubernetes-agent-tentacle/Dockerfile is on dotnet/runtime-deps",
    "linuxserver/ombi": "Ombi-app/Ombi: src/Ombi/Ombi.csproj, net8.0",
    "orchardproject/orchardcore-cms-linux": "OrchardCMS/OrchardCore: Dockerfile is on dotnet/aspnet",
    "lscr.io/linuxserver/prowlarr": "Prowlarr/Prowlarr: src/NzbDrone.Host/Prowlarr.Host.csproj, net10.0",
    "lscr.io/linuxserver/radarr": "Radarr/Radarr: src/NzbDrone.Host/Radarr.Host.csproj, net10.0",
    "ravendb/ravendb": "ravendb/ravendb: docker/ravendb-ubuntu/Dockerfile.x64 is on dotnet/runtime-deps",
    "lscr.io/linuxserver/readarr": "Readarr/Readarr: src/NzbDrone.Host/Readarr.Host.csproj, net6.0",
    "particular/servicecontrol": "Particular/ServiceControl: src/ServiceControl/Dockerfile is on dotnet/aspnet",
    "particular/servicecontrol-audit":
        "Particular/ServiceControl: src/ServiceControl.Audit/Dockerfile is on dotnet/aspnet",
    "particular/servicecontrol-monitoring":
        "Particular/ServiceControl: src/ServiceControl.Monitoring/Dockerfile is on dotnet/aspnet",
    "particular/servicepulse": "Particular/ServicePulse: src/ServicePulse/Dockerfile is on dotnet/aspnet",
    "lscr.io/linuxserver/sonarr": "Sonarr/Sonarr: src/NzbDrone.Host/Sonarr.Host.csproj, net10.0",
    "squidex/squidex": "Squidex/squidex: Dockerfile is on dotnet/aspnet",
    "technitium/dns-server": "TechnitiumSoftware/DnsServer: Dockerfile is on dotnet/aspnet",
}

# The names say both, and Java wins.
BOTH = """
mcr.microsoft.com/dotnet/spark registry.example.com/shop/java-aspnet registry.example.com/shop/aspnet-keycloak
""".split()

NOT_DOTNET = """
nginx redis postgres busybox node python golang registry.k8s.io/pause mcr.microsoft.com/mssql/server
mcr.microsoft.com/dotnet-buildtools/prereqs mcr.microsoft.com/dotnet-buildtools/image-builder
mcr.microsoft.com/azure-storage/azurite mcr.microsoft.com/azure-functions/node mcr.microsoft.com/azure-functions/python
mcr.microsoft.com/devcontainers/base mcr.microsoft.com/aspire/dashboard-proxy mcr.microsoft.com/powershell
mcr.microsoft.com.example.com/shop/web mcrxmicrosoft.com/dotnet/web
dotnet.example.com/shop/web registry.example.com/dotnet/web registry.example.com/dotnet/orders-api
registry.example.com/dotnet-team/node-app registry.example.com/dotnet/nightly/web registry.example.com/dotnet/dashboard
registry.example.com/dotnet/runtime-config registry.example.com/dotnet/framework/web registry.example.com/dotnet/aspnet/web
registry.example.com/shop/runtime registry.example.com/shop/sdk registry.example.com/shop/samples
registry.example.com/shop/monitor registry.example.com/shop/dotnetish registry.example.com/shop/mydotnet
registry.example.com/shop/aspnetish registry.example.com/shop/planet registry.example.com/shop/netcore-switch
vaultwarden/server bitwarden/web bitwarden/nginx bitwarden/mssql ghcr.io/bitwarden/sm-operator
registry.example.com/shop/api registry.example.com/shop/identity registry.example.com/shop/events
linuxserver/bazarr linuxserver/tautulli linuxserver/overseerr fallenbagel/jellyseerr ghcr.io/onedr0p/exportarr
jellyfin/jellyfin-vue rebelcore/jellyfin-exporter registry.example.com/shop/ravendb-exporter
registry.example.com/shop/eventstore registry.example.com/shop/eventstore-projector registry.example.com/shop/garnet
registry.example.com/shop/dns-server registry.example.com/shop/tentacle datalust/seq ghcr.io/actions/actions-runner
""".split()

WRONG_BUT_KNOWN = {
    # Marked, and not .NET: something else that has the runtime's name in its own.
    "registry.example.com/shop/dotnet-docs-site": "dotnet",
    # Not marked, and .NET: an image rebuilt under a name of the company's own, which is most services.
    "registry.example.com/shop/orders": None,
    "registry.example.com/shop/orders-api": None,
    "registry.example.com/shop/aspnetapp": None,
    "registry.example.com/platform/acme-jellyfin": None,
}

NAME = r'resource\.attributes\["container\.image\.name"\]'


def java_images():
    """scripts/check-java-images.py, whose name no import statement can hold."""
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "check-java-images.py")
    spec = importlib.util.spec_from_file_location("check_java_images", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def patterns(path):
    """The four patterns the statement that sets runtime_hint to dotnet on k8s.container.ready has."""
    begins = ('set(attributes["runtime_hint"], "dotnet") where metric.name == "k8s.container.ready" and '
              'attributes["runtime_hint"] == nil and ')
    with open(path, encoding="utf-8") as file:
        held = [line for line in file if 'set(attributes["runtime_hint"], "dotnet") where metric.name ==' in line]
    if len(held) != 1 or begins not in held[0]:
        raise SystemExit(f"check-dotnet-images: {path}: not one statement that sets dotnet where Java is not set: {held}")
    condition = held[0].split(begins, 1)[1].strip().rstrip("'")
    shape = re.sub(rf'IsMatch\({NAME}, "[^"]*"\)', "M", condition)
    if shape != "(M or M or M or M)":
        raise SystemExit(f"check-dotnet-images: {path}: the condition is not one this can read: {shape}")
    return [re.compile(one) for one in re.findall(rf'IsMatch\({NAME}, "([^"]*)"\)', condition)]


def main(arguments):
    java = java_images()
    names = {**{n: "dotnet" for n in [*MICROSOFTS, *MIRRORED, *NAMED, *PROGRAMS]}, **{n: "java" for n in BOTH},
             **{n: None for n in NOT_DOTNET}, **WRONG_BUT_KNOWN}
    if arguments == ["--names"]:
        for name, expected in names.items():
            print(expected or "other", name)
        return
    if len(arguments) != 1:
        raise SystemExit(__doc__)
    # What is Java, or known to be taken for it, stays so. Every other name of that script's is neither.
    for name, expected in {**{n: True for n in java.JAVA}, **{n: False for n in java.NOT_JAVA},
                           **java.WRONG_BUT_KNOWN}.items():
        names.setdefault(name, "java" if expected else None)
    says_java, dotnet = java.says_java(arguments[0]), patterns(arguments[0])
    wrong, used = [], set()
    for name, expected in names.items():
        hits = {number for number, one in enumerate(dotnet) if one.search(name)}
        used |= hits
        said = "java" if says_java(name) else "dotnet" if hits else None
        if said != expected:
            wrong.append(f"{name} is marked {said}, and has to be {expected}")
        if name in BOTH and not hits:
            wrong.append(f"{name} no longer says .NET, so it does not try that Java wins")
    if used != set(range(len(dotnet))):
        wrong.append("a pattern matches none of the names here")
    # Every program on the chart's list is tried here, so none is on it without a place where its runtime was read.
    listed = expand(re.fullmatch(r"\(\^\|/\)\((.*)\)\$", dotnet[3].pattern).group(1))
    tried = {one for one in listed for name in PROGRAMS if name == one or name.endswith("/" + one)}
    wrong += [f"{one} is on the chart's list, and PROGRAMS does not say where its runtime was read"
              for one in sorted(listed - tried)]
    if wrong:
        raise SystemExit("check-dotnet-images: not as the list says:\n  " + "\n  ".join(wrong))
    print(f"{sum(1 for one in names.values() if one == 'dotnet')} images are marked as .NET, "
          f"{sum(1 for one in names.values() if one == 'java')} that are Java stay Java, and "
          f"{sum(1 for one in names.values() if one is None)} are neither; {len(WRONG_BUT_KNOWN)} of these it is known "
          "to get wrong still are")


def expand(alternatives):
    """The names a list such as a|b/(c|d)|e(-f)? stands for. It knows one level of brackets, and no other pattern."""
    found = set()
    for one in re.findall(r"(?:[^|()]|\([^()]*\)\??)+", alternatives):
        before, inner, maybe, after = re.fullmatch(r"([^()]*)(?:\(([^()]*)\)(\??))?(.*)", one).groups()
        if after or re.search(r"[^a-z0-9/|-]", before + (inner or "")):
            raise SystemExit(f"check-dotnet-images: a program that this cannot read: {one}")
        found |= {before + end for end in (inner.split("|") if inner is not None else [""])}
        if maybe:
            found.add(before)
    return found


if __name__ == "__main__":
    main(sys.argv[1:])
