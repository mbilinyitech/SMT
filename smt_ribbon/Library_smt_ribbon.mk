# -*- Mode: makefile-gmake; tab-width: 4; indent-tabs-mode: t; fill-column: 100 -*-
#
# This file is part of the LibreOffice project.
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
#

$(eval $(call gb_Library_Library,smt_ribbon))

$(eval $(call gb_Library_add_exception_objects,smt_ribbon, \
    smt_ribbon/source/smt_ribbon \
))

$(eval $(call gb_Library_set_componentfile,smt_ribbon,smt_ribbon/extension/smt_ribbon,services))

$(eval $(call gb_Library_use_libraries,smt_ribbon, \
    comphelper \
    cppu \
    cppuhelper \
    sal \
    utl \
))

$(eval $(call gb_Library_use_sdk_api,smt_ribbon))

ifeq ($(ENABLE_RUST_RIBBON),TRUE)
$(eval $(call gb_Library_add_defs,smt_ribbon, \
    -DSMT_RIBBON_HAVE_RUST=1 \
))

$(call gb_Library_get_target,smt_ribbon): $(call gb_CustomTarget_get_target,smt_ribbon/cargo)

$(eval $(call gb_Library_add_libs,smt_ribbon, \
    $(SRCDIR)/smt_ribbon/target/release/libsmt_ribbon.a \
    -lpthread \
    -ldl \
    -lm \
))
endif

# vim: set noet sw=4 ts=4:
