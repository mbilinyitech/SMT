/* -*- Mode: C++; tab-width: 4; indent-tabs-mode: nil; c-basic-offset: 4; fill-column: 100 -*- */
/*
 * This file is part of the LibreOffice project.
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */

#include <sal/config.h>

#include <smt_ribbon/smt_ribbon.hxx>

#include <com/sun/star/beans/NamedValue.hpp>
#include <com/sun/star/lang/XServiceInfo.hpp>
#include <com/sun/star/task/XJob.hpp>

#include <comphelper/types.hxx>
#include <cppuhelper/implbase.hxx>
#include <cppuhelper/implementationentry.hxx>
#include <cppuhelper/supportsservice.hxx>
#include <officecfg/Office/UI/ToolbarMode.hxx>
#include <rtl/string.hxx>
#include <rtl/textenc.h>
#include <sal/log.hxx>
#include <unotools/confignode.hxx>

#include <utility>
#include <vector>

using namespace ::com::sun::star;

namespace
{
OString lcl_toUtf8(const OUString& rValue)
{
    return rtl::OUStringToOString(rValue, RTL_TEXTENCODING_UTF8);
}

OUString lcl_fromUtf8(const char* pValue)
{
    if (!pValue)
        return OUString();
    return OStringToOUString(OString(pValue), RTL_TEXTENCODING_UTF8);
}

bool lcl_isUiFileName(const OUString& rMode)
{
    return rMode.startsWith(u"notebookbar") && rMode.endsWith(u".ui")
           && !rMode.isEmpty() && rMode.indexOf(u'/') == -1 && rMode.indexOf(u'\\') == -1
           && rMode.indexOf(u"..") == -1;
}

OUString lcl_trim(std::u16string_view rValue) { return OUString(rValue).trim(); }

OUString lcl_normalizeCommand(const OUString& rCommand)
{
    const OUString aCommand = rCommand.trim();
    if (aCommand.startsWith(u".uno:"))
        return aCommand.copy(6);
    return aCommand;
}
}

namespace smt::ribbon
{
OUString resolveUiFile(std::u16string_view rApp, std::u16string_view rMode)
{
    const OUString aApp = lcl_trim(rApp);
    const OUString aMode = lcl_trim(rMode);
    if (aApp.isEmpty())
        return OUString();

#ifdef SMT_RIBBON_HAVE_RUST
    char aBuffer[64] = {};
    const OString aAppUtf8 = lcl_toUtf8(aApp);
    const OString aModeUtf8 = lcl_toUtf8(aMode);
    const std::size_t nWritten
        = smt_ribbon_resolve_ui_file(aAppUtf8.getStr(), aModeUtf8.getStr(), aBuffer, sizeof(aBuffer));
    return nWritten == 0 ? OUString() : lcl_fromUtf8(aBuffer);
#else
    if (aMode.isEmpty() || aMode.equalsIgnoreAsciiCase(u"Default")
        || aMode.equalsIgnoreAsciiCase(u"Single"))
        return OUString();
    return lcl_isUiFileName(aMode) ? aMode : OUString();
#endif
}

bool shouldShow(std::u16string_view rActiveMode, std::span<const ModeEntry> aModes)
{
    if (aModes.empty())
        return false;

    const OUString aActive = lcl_trim(rActiveMode);
    if (aActive.isEmpty())
        return false;

#ifdef SMT_RIBBON_HAVE_RUST
    std::vector<OString> aArguments;
    aArguments.reserve(aModes.size());
    for (const auto& rMode : aModes)
        aArguments.push_back(lcl_toUtf8(rMode.commandArg.trim()));

    std::vector<SmtRibbonModeEntry> aEntries;
    aEntries.reserve(aModes.size());
    for (std::size_t i = 0; i < aModes.size(); ++i)
        aEntries.push_back({ aArguments[i].getStr(), aModes[i].hasNotebookbar ? 1 : 0 });

    const OString aActiveUtf8 = lcl_toUtf8(aActive);
    return smt_ribbon_should_show(aActiveUtf8.getStr(), aEntries.data(), aEntries.size()) != 0;
#else
    for (const auto& rMode : aModes)
    {
        if (rMode.commandArg.trim() == aActive)
            return rMode.hasNotebookbar;
    }
    return false;
#endif
}

bool validateCommand(std::u16string_view rCommand, std::span<const OUString> aKnownCommands)
{
    const OUString aCommand = lcl_normalizeCommand(OUString(rCommand));
    if (aCommand.isEmpty() || aKnownCommands.empty())
        return false;

#ifdef SMT_RIBBON_HAVE_RUST
    std::vector<OString> aKnownUtf8;
    aKnownUtf8.reserve(aKnownCommands.size());
    for (const auto& rKnown : aKnownCommands)
        aKnownUtf8.push_back(lcl_toUtf8(rKnown));

    std::vector<const char*> aPointers;
    aPointers.reserve(aKnownUtf8.size());
    for (const auto& rKnown : aKnownUtf8)
        aPointers.push_back(rKnown.getStr());

    const OString aCommandUtf8 = lcl_toUtf8(aCommand);
    return smt_ribbon_validate_command(aCommandUtf8.getStr(), aPointers.data(), aPointers.size())
           != 0;
#else
    for (const auto& rKnown : aKnownCommands)
    {
        if (lcl_normalizeCommand(rKnown) == aCommand)
            return true;
    }
    return false;
#endif
}

OUString version()
{
#ifdef SMT_RIBBON_HAVE_RUST
    return lcl_fromUtf8(smt_ribbon_version());
#else
    return u"cpp-fallback"_ustr;
#endif
}
}

namespace
{
/*
 * RibbonModeJob: keeps ActiveBase in sync with Applications/Base/Active, so the Base module shows
 * the NotebookBar mode the user selected. The decision itself is made by the Rust engine.
 */
constexpr OUStringLiteral IMPLEMENTATION_NAME = u"org.smt.comp.RibbonModeJob";
constexpr OUStringLiteral SERVICE_NAME = u"com.sun.star.task.Job";

class RibbonModeJob final : public cppu::WeakImplHelper<css::task::XJob, css::lang::XServiceInfo>
{
public:
    explicit RibbonModeJob(css::uno::Reference<css::uno::XComponentContext> xContext)
        : m_xContext(std::move(xContext))
    {
    }

    static css::uno::Reference<css::uno::XInterface>
        SAL_CALL create(const css::uno::Reference<css::uno::XComponentContext>& xContext)
    {
        return static_cast<cppu::OWeakObject*>(new RibbonModeJob(xContext));
    }

    static OUString SAL_CALL getStaticImplementationName();

    static css::uno::Sequence<OUString> SAL_CALL getStaticSupportedServiceNames()
    {
        return { SERVICE_NAME };
    }

    // css::lang::XServiceInfo
    OUString SAL_CALL getImplementationName() override { return getStaticImplementationName(); }

    sal_Bool SAL_CALL supportsService(const OUString& rServiceName) override
    {
        return cppu::supportsService(this, rServiceName);
    }

    css::uno::Sequence<OUString> SAL_CALL getSupportedServiceNames() override
    {
        return getStaticSupportedServiceNames();
    }

    // css::task::XJob
    css::uno::Any SAL_CALL execute(const css::uno::Sequence<css::beans::NamedValue>&) override;

private:
    css::uno::Reference<css::uno::XComponentContext> m_xContext;
};

OUString RibbonModeJob::getStaticImplementationName() { return IMPLEMENTATION_NAME; }

css::uno::Any RibbonModeJob::execute(const css::uno::Sequence<css::beans::NamedValue>&)
{
    const utl::OConfigurationTreeRoot aAppNode(
        m_xContext, u"org.openoffice.Office.UI.ToolbarMode/Applications/Base"_ustr, false);
    if (!aAppNode.isValid())
        return {};

    const OUString aActiveMode = comphelper::getString(aAppNode.getNodeValue(u"Active"_ustr));
    const OUString aUiFile = smt::ribbon::resolveUiFile(u"Base"_ustr, aActiveMode);
    if (aUiFile.isEmpty())
        return {};

    if (officecfg::Office::UI::ToolbarMode::ActiveBase::get() != aUiFile)
    {
        officecfg::Office::UI::ToolbarMode::ActiveBase::set(aUiFile);
        SAL_INFO("smt.ribbon", "Base ribbon mode '" << aActiveMode << "' resolved to '" << aUiFile
                                                    << "'");
    }
    return {};
}

cppu::ImplementationEntry const aServices[] = {
    { &RibbonModeJob::create, &RibbonModeJob::getStaticImplementationName,
      &RibbonModeJob::getStaticSupportedServiceNames, &cppu::createSingleComponentFactory, nullptr,
      0 },
    { nullptr, nullptr, nullptr, nullptr, nullptr, 0 }
};
}

extern "C" SAL_DLLPUBLIC_EXPORT void*
component_getFactory(char const* pImplName, void* pServiceManager, void* pRegistryKey)
{
    return cppu::component_getFactoryHelper(pImplName, pServiceManager, pRegistryKey, aServices);
}

extern "C" SAL_DLLPUBLIC_EXPORT void
component_getImplementationEnvironment(char const** ppEnvTypeName, uno_Environment**)
{
    *ppEnvTypeName = CPPU_CURRENT_LANGUAGE_BINDING_NAME;
}

/* vim:set shiftwidth=4 softtabstop=4 expandtab cinoptions=b1,g0,N-s cinkeys+=0=break: */
