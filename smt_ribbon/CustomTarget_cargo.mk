# -*- Mode: makefile-gmake; tab-width: 4; indent-tabs-mode: t; fill-column: 100 -*-
#
# This file is part of the LibreOffice project.
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
#

$(eval $(call gb_CustomTarget_CustomTarget,smt_ribbon/cargo))

.PHONY: $(call gb_CustomTarget_get_target,smt_ribbon/cargo)
$(call gb_CustomTarget_get_target,smt_ribbon/cargo):
	$(call gb_Output_announce,$(subst $(WORKDIR)/,,$@),$(true),CUS,3)
	cd $(SRCDIR)/smt_ribbon && cargo build --release --offline

$(call gb_CustomTarget_get_clean_target,smt_ribbon/cargo):
	$(call gb_Output_announce,smt_ribbon/cargo,$(false),CUS,3)
	rm -rf $(SRCDIR)/smt_ribbon/target

# vim: set noet sw=4 ts=4:
